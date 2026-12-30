use crate::instance;
use crate::settings::Settings;
use async_io::Async;
use futures_lite::io::{AsyncReadExt, AsyncWriteExt};
use gpui::{AsyncWindowContext, WeakEntity};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;
const RETRY: Duration = Duration::from_millis(500);
const MAX_LINE: usize = 16 * 1024 + 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusInput {
    Up, Down, Left, Right, Accept, Back, Delete, Menu, }
impl FocusInput {
    pub fn parse(input: &str) -> Option<Self> {
        match input {
            "up" => Some(Self::Up), "down" => Some(Self::Down), "left" => Some(Self::Left), "right" => Some(Self::Right), "accept" => Some(Self::Accept), "back" => Some(Self::Back), "delete" => Some(Self::Delete),
            "menu" => Some(Self::Menu), _ => None, }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Focus(FocusInput), Declared { ok: bool, error: Option<String> }, Ignored, }
fn socket_from(runtime: Option<OsString>) -> Option<PathBuf> {
    let runtime = runtime.filter(|runtime| !runtime.is_empty())?;
    Some(PathBuf::from(runtime).join("denial/gamepad.sock"))
}
pub fn socket_path() -> Option<PathBuf> {
    socket_from(std::env::var_os("XDG_RUNTIME_DIR"))
}
pub fn declare_line(app: &str) -> String {
    let mut line = json!({
        "v": 1, "type": "declare", "app": app, "role": "ui", "capabilities": ["focus"], }).to_string();
    line.push('\n');
    line
}
pub fn parse_line(line: &str) -> Result<Reply, serde_json::Error> {
    let message: Value = serde_json::from_str(line)?;
    if message.get("v").and_then(Value::as_u64) != Some(1) {
        return Ok(Reply::Ignored);
    }
    match message.get("type").and_then(Value::as_str) {
        Some("declared") => Ok(Reply::Declared {
            ok: message.get("ok").and_then(Value::as_bool).unwrap_or(false), error: message.get("error").and_then(Value::as_str).map(str::to_owned), }), Some("event") => {
            let event = message.get("event");
            if event.and_then(|event| event.get("type")).and_then(Value::as_str)
                != Some("focus")
            {
                return Ok(Reply::Ignored);
            }
            match event.and_then(|event| event.get("input")).and_then(Value::as_str).and_then(FocusInput::parse)
            {
                Some(input) => Ok(Reply::Focus(input)), None => Ok(Reply::Ignored), }
        }
        _ => Ok(Reply::Ignored), }
}
fn report(message: String, logged: &mut Option<String>) {
    if logged.as_deref() != Some(message.as_str()) {
        eprintln!("settings: gamepad service: {message}");
        *logged = Some(message);
    }
}
pub async fn follow(this: WeakEntity<Settings>, cx: &mut AsyncWindowContext) {
    let Some(socket) = socket_path() else {
        eprintln!("settings: gamepad service: XDG_RUNTIME_DIR is not set");
        return;
    };
    let declaration = declare_line(instance::NAME);
    let mut logged: Option<String> = None;
    let mut malformed: Option<String> = None;
    loop {
        let mut connection = match Async::<UnixStream>::connect(&socket).await {
            Ok(connection) => connection, Err(error) => {
                report( format!("cannot connect to {}: {error}", socket.display()), &mut logged, );
                cx.background_executor().timer(RETRY).await;
                continue;
            }
        };
        if let Err(error) = connection.write_all(declaration.as_bytes()).await {
            report(format!("cannot declare: {error}"), &mut logged);
            cx.background_executor().timer(RETRY).await;
            continue;
        }
        let mut pending: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = match connection.read(&mut chunk).await {
                Ok(n) => n, Err(error) => {
                    report(format!("read failed: {error}"), &mut logged);
                    break;
                }
            };
            if n == 0 {
                report("service closed the connection".into(), &mut logged);
                break;
            }
            pending.extend_from_slice(&chunk[..n]);
            let mut closed = false;
            while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                let raw: Vec<u8> = pending.drain(..=end).collect();
                if raw.len() > MAX_LINE {
                    report(format!("line exceeds {MAX_LINE} bytes"), &mut logged);
                    closed = true;
                    break;
                }
                let line = String::from_utf8_lossy(&raw);
                match parse_line(&line) {
                    Ok(Reply::Focus(input)) => {
                        logged = None;
                        if this.update_in(cx, |view, window, cx| view.gamepad_focus(input, window, cx)).is_err()
                        {
                            return;
                        }
                    }
                    Ok(Reply::Declared { ok: true, .. }) => logged = None, Ok(Reply::Declared { ok: false, error }) => {
                        let why = error.unwrap_or_else(|| "refused".into());
                        report(format!("declaration refused: {why}"), &mut logged);
                        closed = true;
                        break;
                    }
                    Ok(Reply::Ignored) => {}
                    Err(error) => {
                        report(format!("malformed message: {error}"), &mut malformed);
                    }
                }
            }
            if closed {
                break;
            }
            if pending.len() > MAX_LINE {
                report(format!("line exceeds {MAX_LINE} bytes"), &mut logged);
                break;
            }
        }
        cx.background_executor().timer(RETRY).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn declare_and_parse_protocol() {
        let line = declare_line("org.denialwm.Settings");
        assert!(line.ends_with('\n'));
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value, json!({"v":1,"type":"declare","app":"org.denialwm.Settings","role":"ui","capabilities":["focus"]}));
        assert_eq!(parse_line(r#"{"v":1,"type":"declared","ok":true,"id":7}"#).unwrap(), Reply::Declared { ok: true, error: None });
        assert_eq!(parse_line(r#"{"v":1,"type":"declared","ok":false,"error":"superseded"}"#).unwrap(), Reply::Declared { ok: false, error: Some("superseded".into()) });
        assert_eq!(parse_line(r#"{"v":1,"type":"declared","ok":false}"#).unwrap(), Reply::Declared { ok: false, error: None });
        for (wire, expected) in [("up", FocusInput::Up), ("down", FocusInput::Down), ("left", FocusInput::Left), ("right", FocusInput::Right), ("accept", FocusInput::Accept), ("back", FocusInput::Back), ("delete", FocusInput::Delete), ("menu", FocusInput::Menu)] {
            let line = format!(r#"{{"v":1,"type":"event","event":{{"type":"focus","input":"{wire}"}}}}"#);
            assert_eq!(parse_line(&line).unwrap(), Reply::Focus(expected));
        }
        assert!(parse_line("not json").is_err());
        for line in [ r#"{"v":2,"type":"event","event":{"type":"focus","input":"up"}}"#, r#"{"v":1,"type":"event","event":{"type":"osk_input","input":"select"}}"#,
            r#"{"v":1,"type":"event","event":{"type":"focus","input":"jump"}}"#, r#"{"v":1,"type":"event","event":{"type":"focus"}}"#, r#"{"v":1,"type":"event"}"#, r#"{"v":1,"type":"something_else"}"#, ] {
            assert_eq!(parse_line(line).unwrap(), Reply::Ignored, "{line}");
        }
        assert_eq!(parse_line(r#"{"v":1,"type":"event","extra":1,"event":{"type":"focus","input":"down","future":true}}"#).unwrap(), Reply::Focus(FocusInput::Down));
    }
    #[test]
    fn resolves_socket_path() {
        assert_eq!(socket_from(None), None);
        assert_eq!(socket_from(Some(OsString::new())), None);
        assert_eq!(socket_from(Some(OsString::from("/run/user/1000"))), Some(PathBuf::from("/run/user/1000/denial/gamepad.sock")));
    }
}
