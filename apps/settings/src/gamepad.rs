use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
pub const VERSION: u32 = 5;
pub const OLDEST_VERSION: u32 = 1;
pub const DEFAULT_DEADZONE: f32 = 0.15;
pub const MAX_BYTES: usize = 256 * 1024;
pub const HOME_LONG_MS: u32 = 500;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppOverrideMode {
    Mk, Passthrough, }
impl AppOverrideMode {
    pub fn label(self) -> &'static str {
        match self {
            AppOverrideMode::Mk => "Mouse & keyboard (mk)", AppOverrideMode::Passthrough => "Passthrough", }
    }
}
pub fn valid_app_id(app_id: &str) -> bool {
    !app_id.is_empty() && app_id.len() <= 256
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyBehavior {
    #[default]
    Hold, Tap, Latch, }
impl KeyBehavior {
    pub fn is_hold(&self) -> bool {
        *self == KeyBehavior::Hold
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerId {
    Base, Overlay, Osk, Navigation, }
impl LayerId {
    pub const ALL: [LayerId; 4] = [ LayerId::Base, LayerId::Overlay, LayerId::Osk, LayerId::Navigation, ];
    pub fn key(self) -> &'static str {
        match self {
            LayerId::Base => "base", LayerId::Overlay => "overlay", LayerId::Osk => "osk", LayerId::Navigation => "navigation", }
    }
    pub fn label(self) -> &'static str {
        match self {
            LayerId::Base => "Normal", LayerId::Overlay => "Overlay", LayerId::Osk => "OSK", LayerId::Navigation => "Navigation", }
    }
    pub fn detail(self) -> &'static str {
        match self {
            LayerId::Base => {
                "Normal mouse and keyboard mode, while the overlay is not held and the on-screen keyboard is hidden. Right stick directions default to pointer movement."
            }
            LayerId::Overlay => {
                "While the overlay button is held (Right Trigger by default). Right stick directions default to pointer movement."
            }
            LayerId::Osk => {
                "While Denial's on-screen keyboard is visible. Right stick directions default to pointer movement."
            }
            LayerId::Navigation => {
                "While a gamepad-aware UI (Settings, OSK, Home, Recents) has focus; focus and accept/back events go to the focused UI. Right stick directions default to pointer movement."
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    A, B, X, Y, DpadUp, DpadDown, DpadLeft, DpadRight, LeftStickUp, LeftStickDown, LeftStickLeft, LeftStickRight, RightStickUp, RightStickDown, RightStickLeft, RightStickRight, L3, R3, Lt, Rt, Lb, Rb, Select, Start,
    Mode, }
struct ControlMeta {
    key: &'static str, label: &'static str, short: &'static str, physical: &'static str, }
static CONTROL_META_PACKED: &str = "a|A|A|Physical bottom · BTN_SOUTH;b|B|B|Physical right · BTN_EAST;x|X|X|Physical left · BTN_NORTH;y|Y|Y|Physical top · BTN_WEST;dpad_up|D-pad Up|↑|D-pad up · ABS_HAT0Y -1;dpad_down|D-pad Down|↓|D-pad down · ABS_HAT0Y 1;dpad_left|D-pad Left|←|D-pad left · ABS_HAT0X -1;dpad_right|D-pad Right|→|D-pad right · ABS_HAT0X 1;left_stick_up|Left stick Up|↑|Left stick up · ABS_Y -1;left_stick_down|Left stick Down|↓|Left stick down · ABS_Y 1;left_stick_left|Left stick Left|←|Left stick left · ABS_X -1;left_stick_right|Left stick Right|→|Left stick right · ABS_X 1;right_stick_up|Right stick Up|↑|Right stick up · ABS_RY/ABS_RZ -1;right_stick_down|Right stick Down|↓|Right stick down · ABS_RY/ABS_RZ 1;right_stick_left|Right stick Left|←|Right stick left · ABS_RX/ABS_Z -1;right_stick_right|Right stick Right|→|Right stick right · ABS_RX/ABS_Z 1;l3|L3 (left stick click)|L3|Left stick click · BTN_THUMBL;r3|R3 (right stick click)|R3|Right stick click · BTN_THUMBR;lt|LT (left trigger)|LT|Left trigger · ABS_BRAKE (or ABS_Z);rt|RT (right trigger)|RT|Right trigger · ABS_GAS (or ABS_RZ);lb|LB (left shoulder)|LB|Left shoulder · BTN_TL;rb|RB (right shoulder)|RB|Right shoulder · BTN_TR;select|View (Select)|Sel|Select/view · BTN_SELECT;start|Menu (Start)|Start|Start/menu · BTN_START;mode|Guide (Mode/Home)|Mode|Mode/home · BTN_MODE";
fn control_meta(index: usize) -> ControlMeta {
    let mut fields = CONTROL_META_PACKED.split(';').nth(index).unwrap_or_default().split('|');
    ControlMeta {
        key: fields.next().unwrap_or_default(), label: fields.next().unwrap_or_default(), short: fields.next().unwrap_or_default(), physical: fields.next().unwrap_or_default(), }
}
static META: LazyLock<[ControlMeta; 25]> = LazyLock::new(|| std::array::from_fn(control_meta));
impl Control {
    pub const ALL: [Control; 25] = [ Control::A, Control::B, Control::X, Control::Y, Control::DpadUp, Control::DpadDown, Control::DpadLeft, Control::DpadRight, Control::LeftStickUp, Control::LeftStickDown,
        Control::LeftStickLeft, Control::LeftStickRight, Control::RightStickUp, Control::RightStickDown, Control::RightStickLeft, Control::RightStickRight, Control::L3, Control::R3, Control::Lt, Control::Rt, Control::Lb,
        Control::Rb, Control::Select, Control::Start, Control::Mode, ];
    fn meta(self) -> &'static ControlMeta {
        &META[self as usize]
    }
    pub fn key(self) -> &'static str {
        self.meta().key
    }
    pub fn label(self) -> &'static str {
        self.meta().label
    }
    pub fn short_label(self) -> &'static str {
        self.meta().short
    }
    pub fn physical(self, swap_ab: bool) -> &'static str {
        let physical = if swap_ab {
            match self {
                Control::A => Control::B, Control::B => Control::A, other => other, }
        } else {
            self
        };
        physical.meta().physical
    }
    pub fn is_axis_derived(self) -> bool {
        matches!( self, Control::LeftStickUp
                | Control::LeftStickDown
                | Control::LeftStickLeft
                | Control::LeftStickRight
                | Control::RightStickUp
                | Control::RightStickDown
                | Control::RightStickLeft
                | Control::RightStickRight
                | Control::DpadUp
                | Control::DpadDown
                | Control::DpadLeft
                | Control::DpadRight
                | Control::Lt
                | Control::Rt
        )
    }
    pub fn is_chord_button(self) -> bool {
        !self.is_axis_derived()
    }
    pub fn is_right_stick(self) -> bool {
        matches!( self, Control::RightStickUp
                | Control::RightStickDown
                | Control::RightStickLeft
                | Control::RightStickRight
        )
    }
    pub fn face_bottom(swap_ab: bool) -> Control {
        if swap_ab { Control::B } else { Control::A }
    }
    pub fn face_right(swap_ab: bool) -> Control {
        if swap_ab { Control::A } else { Control::B }
    }
}
pub const CHORD_CONTROLS: [Control; 11] = [ Control::Mode, Control::Select, Control::Start, Control::A, Control::B, Control::X, Control::Y, Control::Lb, Control::Rb, Control::L3, Control::R3, ];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OskVerb {
    Up, Down, Left, Right, Select, Backspace, Space, Shift, Enter, Dismiss, CandidatePrev, CandidateNext, }
impl OskVerb {
    pub const ALL: [OskVerb; 12] = [ OskVerb::Up, OskVerb::Down, OskVerb::Left, OskVerb::Right, OskVerb::Select, OskVerb::Backspace, OskVerb::Space, OskVerb::Shift, OskVerb::Enter, OskVerb::Dismiss,
        OskVerb::CandidatePrev, OskVerb::CandidateNext, ];
    pub fn label(self) -> &'static str {
        match self {
            OskVerb::Up => "Focus up", OskVerb::Down => "Focus down", OskVerb::Left => "Focus left", OskVerb::Right => "Focus right", OskVerb::Select => "Select key", OskVerb::Backspace => "Backspace",
            OskVerb::Space => "Space", OskVerb::Shift => "Shift", OskVerb::Enter => "Enter", OskVerb::Dismiss => "Dismiss keyboard", OskVerb::CandidatePrev => "Previous candidate",
            OskVerb::CandidateNext => "Next candidate", }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavVerb {
    Up, Down, Left, Right, Select, Back, Kill, }
impl NavVerb {
    pub const ALL: [NavVerb; 7] = [ NavVerb::Up, NavVerb::Down, NavVerb::Left, NavVerb::Right, NavVerb::Select, NavVerb::Back, NavVerb::Kill, ];
    pub fn label(self) -> &'static str {
        match self {
            NavVerb::Up => "Up", NavVerb::Down => "Down", NavVerb::Left => "Left", NavVerb::Right => "Right", NavVerb::Select => "Select", NavVerb::Back => "Back", NavVerb::Kill => "Close app", }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusVerb {
    Up, Down, Left, Right, Accept, Back, Delete, Menu, }
impl FocusVerb {
    pub const ALL: [FocusVerb; 8] = [ FocusVerb::Up, FocusVerb::Down, FocusVerb::Left, FocusVerb::Right, FocusVerb::Accept, FocusVerb::Back, FocusVerb::Delete, FocusVerb::Menu, ];
    pub fn label(self) -> &'static str {
        match self {
            FocusVerb::Up => "Up", FocusVerb::Down => "Down", FocusVerb::Left => "Left", FocusVerb::Right => "Right", FocusVerb::Accept => "Accept", FocusVerb::Back => "Back", FocusVerb::Delete => "Delete",
            FocusVerb::Menu => "Menu", }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left, Right, Middle, }
impl MouseButton {
    pub const ALL: [MouseButton; 3] = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    pub fn label(self) -> &'static str {
        match self {
            MouseButton::Left => "Left mouse button", MouseButton::Right => "Right mouse button", MouseButton::Middle => "Middle mouse button", }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollAxis {
    Vertical, Horizontal, }
fn default_home_long_ms() -> u32 {
    HOME_LONG_MS
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    None, Key {
        key: String,
        #[serde(default, skip_serializing_if = "KeyBehavior::is_hold")]
        behavior: KeyBehavior, }, Chord {
        keys: Vec<String>, }, MouseButton {
        button: MouseButton, }, Scroll {
        axis: ScrollAxis, direction: i8, }, SlowPointer, Pointer, Focus {
        input: FocusVerb, }, HoldLayer {
        layer: LayerId, }, OskToggle, OskInput {
        input: OskVerb,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback: Option<OskVerb>, }, NavInput {
        input: NavVerb, }, AppDrawer, ControlCenter, Home, Recents, HomeRecents {
        #[serde(default = "default_home_long_ms")]
        long_ms: u32, }, }
impl Action {
    pub fn summary(&self) -> String {
        match self {
            Action::None => "Unassigned".into(), Action::Key { key, behavior } => {
                let label = key_label(key);
                match behavior {
                    KeyBehavior::Hold => label.to_owned(), KeyBehavior::Tap => format!("Tap {label}"), KeyBehavior::Latch => format!("Latch {label}"), }
            }
            Action::Chord { keys } => keys.iter().map(|key| key_label(key)).collect::<Vec<_>>().join(" + "), Action::MouseButton { button } => button.label().into(),
            Action::Scroll { axis, direction } => match (axis, direction.is_negative()) {
                (ScrollAxis::Vertical, false) => "Scroll up".into(), (ScrollAxis::Vertical, true) => "Scroll down".into(), (ScrollAxis::Horizontal, false) => "Scroll right".into(),
                (ScrollAxis::Horizontal, true) => "Scroll left".into(), }, Action::SlowPointer => "Slow pointer".into(), Action::Pointer => "Pointer".into(),
            Action::Focus { input } => format!("Focus: {}", input.label()), Action::HoldLayer { layer } => {
                format!("Hold for {} layer", layer.label().to_lowercase())
            }
            Action::OskToggle => "Toggle on-screen keyboard".into(), Action::OskInput { input, fallback } => match (input, fallback) {
                (OskVerb::CandidatePrev, Some(OskVerb::Shift)) => {
                    "Previous candidate (or Shift)".into()
                }
                (OskVerb::CandidateNext, Some(OskVerb::Space)) => {
                    "Next candidate (or Space)".into()
                }
                (input, Some(fallback)) => {
                    format!("OSK: {} (or {})", input.label(), fallback.label())
                }
                (input, None) => format!("OSK: {}", input.label()), }, Action::NavInput { input } => format!("Navigate: {}", input.label()), Action::AppDrawer => "App drawer".into(),
            Action::ControlCenter => "Control center".into(), Action::Home => "Home".into(), Action::Recents => "Recents".into(), Action::HomeRecents { .. } => "Home (hold: Recents)".into(), }
    }
}
#[derive(Clone, Copy)]
pub struct KeyDef {
    pub name: &'static str,
    pub label: &'static str, }
static KEYS_PACKED: &str = "KEY_ESC=Esc|KEY_1=1|KEY_2=2|KEY_3=3|KEY_4=4|KEY_5=5|KEY_6=6|KEY_7=7|KEY_8=8|KEY_9=9|KEY_0=0|KEY_MINUS=Minus|KEY_EQUAL=Equal|KEY_BACKSPACE=Backspace|KEY_TAB=Tab|KEY_Q=Q|KEY_W=W|KEY_E=E|KEY_R=R|KEY_T=T|KEY_Y=Y|KEY_U=U|KEY_I=I|KEY_O=O|KEY_P=P|KEY_LEFTBRACE=Left Brace|KEY_RIGHTBRACE=Right Brace|KEY_ENTER=Enter|KEY_LEFTCTRL=Ctrl|KEY_A=A|KEY_S=S|KEY_D=D|KEY_F=F|KEY_G=G|KEY_H=H|KEY_J=J|KEY_K=K|KEY_L=L|KEY_SEMICOLON=Semicolon|KEY_APOSTROPHE=Apostrophe|KEY_GRAVE=Grave|KEY_LEFTSHIFT=Shift|KEY_BACKSLASH=Backslash|KEY_Z=Z|KEY_X=X|KEY_C=C|KEY_V=V|KEY_B=B|KEY_N=N|KEY_M=M|KEY_COMMA=Comma|KEY_DOT=Dot|KEY_SLASH=Slash|KEY_RIGHTSHIFT=Right Shift|KEY_KPASTERISK=Kpasterisk|KEY_LEFTALT=Alt|KEY_SPACE=Space|KEY_CAPSLOCK=Caps Lock|KEY_F1=F1|KEY_F2=F2|KEY_F3=F3|KEY_F4=F4|KEY_F5=F5|KEY_F6=F6|KEY_F7=F7|KEY_F8=F8|KEY_F9=F9|KEY_F10=F10|KEY_NUMLOCK=Numlock|KEY_SCROLLLOCK=Scrolllock|KEY_KP7=Keypad 7|KEY_KP8=Keypad 8|KEY_KP9=Keypad 9|KEY_KPMINUS=Kpminus|KEY_KP4=Keypad 4|KEY_KP5=Keypad 5|KEY_KP6=Keypad 6|KEY_KPPLUS=Kpplus|KEY_KP1=Keypad 1|KEY_KP2=Keypad 2|KEY_KP3=Keypad 3|KEY_KP0=Keypad 0|KEY_KPDOT=Kpdot|KEY_ZENKAKUHANKAKU=Zenkakuhankaku|KEY_102ND=102Nd|KEY_F11=F11|KEY_F12=F12|KEY_RO=Ro|KEY_KATAKANA=Katakana|KEY_HIRAGANA=Hiragana|KEY_HENKAN=Henkan|KEY_KATAKANAHIRAGANA=Katakanahiragana|KEY_MUHENKAN=Muhenkan|KEY_KPJPCOMMA=Kpjpcomma|KEY_KPENTER=Keypad Enter|KEY_RIGHTCTRL=Right Ctrl|KEY_KPSLASH=Kpslash|KEY_SYSRQ=SysRq|KEY_RIGHTALT=Right Alt|KEY_LINEFEED=Linefeed|KEY_HOME=Home|KEY_UP=Up|KEY_PAGEUP=Page Up|KEY_LEFT=Left|KEY_RIGHT=Right|KEY_END=End|KEY_DOWN=Down|KEY_PAGEDOWN=Page Down|KEY_INSERT=Insert|KEY_DELETE=Delete|KEY_MACRO=Macro|KEY_MUTE=Mute|KEY_VOLUMEDOWN=Volume Down|KEY_VOLUMEUP=Volume Up|KEY_POWER=Power|KEY_KPEQUAL=Kpequal|KEY_KPPLUSMINUS=Kpplusminus|KEY_PAUSE=Pause|KEY_SCALE=Scale|KEY_KPCOMMA=Kpcomma|KEY_HANGEUL=Hangeul|KEY_HANGUEL=Hanguel|KEY_HANJA=Hanja|KEY_YEN=Yen|KEY_LEFTMETA=Super|KEY_RIGHTMETA=Right Super|KEY_COMPOSE=Compose|KEY_STOP=Stop|KEY_AGAIN=Again|KEY_PROPS=Props|KEY_UNDO=Undo|KEY_FRONT=Front|KEY_COPY=Copy|KEY_OPEN=Open|KEY_PASTE=Paste|KEY_FIND=Find|KEY_CUT=Cut|KEY_HELP=Help|KEY_MENU=Menu|KEY_CALC=Calc|KEY_SETUP=Setup|KEY_SLEEP=Sleep|KEY_WAKEUP=Wake Up|KEY_FILE=File|KEY_SENDFILE=Sendfile|KEY_DELETEFILE=Deletefile|KEY_XFER=Xfer|KEY_PROG1=Prog1|KEY_PROG2=Prog2|KEY_WWW=Www|KEY_MSDOS=Msdos|KEY_COFFEE=Coffee|KEY_SCREENLOCK=Screenlock|KEY_DIRECTION=Direction|KEY_CYCLEWINDOWS=Cyclewindows|KEY_MAIL=Mail|KEY_BOOKMARKS=Bookmarks|KEY_COMPUTER=Computer|KEY_BACK=Back|KEY_FORWARD=Forward|KEY_CLOSECD=Closecd|KEY_EJECTCD=Ejectcd|KEY_EJECTCLOSECD=Ejectclosecd|KEY_NEXTSONG=Next Track|KEY_PLAYPAUSE=Play/Pause|KEY_PREVIOUSSONG=Previous Track|KEY_STOPCD=Stop|KEY_RECORD=Record|KEY_REWIND=Rewind|KEY_PHONE=Phone|KEY_ISO=Iso|KEY_CONFIG=Config|KEY_HOMEPAGE=Homepage|KEY_REFRESH=Refresh|KEY_EXIT=Exit|KEY_MOVE=Move|KEY_EDIT=Edit|KEY_SCROLLUP=Scrollup|KEY_SCROLLDOWN=Scrolldown|KEY_KPLEFTPAREN=Kpleftparen|KEY_KPRIGHTPAREN=Kprightparen|KEY_NEW=New|KEY_REDO=Redo|KEY_F13=F13|KEY_F14=F14|KEY_F15=F15|KEY_F16=F16|KEY_F17=F17|KEY_F18=F18|KEY_F19=F19|KEY_F20=F20|KEY_F21=F21|KEY_F22=F22|KEY_F23=F23|KEY_F24=F24|KEY_PLAYCD=Playcd|KEY_PAUSECD=Pausecd|KEY_PROG3=Prog3|KEY_PROG4=Prog4|KEY_DASHBOARD=Dashboard|KEY_SUSPEND=Suspend|KEY_CLOSE=Close|KEY_PLAY=Play|KEY_FASTFORWARD=Fastforward|KEY_BASSBOOST=Bassboost|KEY_PRINT=Print Screen|KEY_HP=Hp|KEY_CAMERA=Camera|KEY_SOUND=Sound|KEY_QUESTION=Question|KEY_EMAIL=Email|KEY_CHAT=Chat|KEY_SEARCH=Search|KEY_CONNECT=Connect|KEY_FINANCE=Finance|KEY_SPORT=Sport|KEY_SHOP=Shop|KEY_ALTERASE=Alterase|KEY_CANCEL=Cancel|KEY_BRIGHTNESSDOWN=Brightness Down|KEY_BRIGHTNESSUP=Brightness Up|KEY_MEDIA=Media|KEY_SWITCHVIDEOMODE=Switchvideomode|KEY_KBDILLUMTOGGLE=Kbdillumtoggle|KEY_KBDILLUMDOWN=Keyboard Light Down|KEY_KBDILLUMUP=Keyboard Light Up|KEY_SEND=Send|KEY_REPLY=Reply|KEY_FORWARDMAIL=Forwardmail|KEY_SAVE=Save|KEY_DOCUMENTS=Documents|KEY_BATTERY=Battery|KEY_BLUETOOTH=Bluetooth|KEY_WLAN=Wlan|KEY_UWB=Uwb|KEY_UNKNOWN=Unknown|KEY_VIDEO_NEXT=Video Next|KEY_VIDEO_PREV=Video Prev|KEY_BRIGHTNESS_CYCLE=Brightness Cycle|KEY_BRIGHTNESS_AUTO=Brightness Auto|KEY_BRIGHTNESS_ZERO=Brightness Zero|KEY_DISPLAY_OFF=Display Off|KEY_WWAN=Wwan|KEY_WIMAX=Wimax|KEY_RFKILL=Rfkill|KEY_MICMUTE=Mic Mute";
fn key_entry(entry: &'static str) -> KeyDef {
    let (name, label) = entry.split_once('=').unwrap_or((entry, entry));
    KeyDef { name, label }
}
pub fn keys() -> impl Iterator<Item = KeyDef> {
    KEYS_PACKED.split('|').map(key_entry)
}
pub fn key_count() -> usize {
    KEYS_PACKED.matches('|').count() + 1
}
pub fn key_at(index: usize) -> Option<KeyDef> {
    keys().nth(index)
}
pub fn key_label(name: &str) -> &str {
    keys().find(|key| key.name == name).map_or(name, |key| key.label)
}
pub fn is_known_key(name: &str) -> bool {
    keys().any(|key| key.name == name)
}
pub fn parse_custom_key(text: &str) -> Option<String> {
    let raw = text.trim().to_ascii_uppercase();
    if raw.is_empty() {
        return None;
    }
    let candidate = if raw.starts_with("KEY_") {
        raw
    } else {
        format!("KEY_{raw}")
    };
    is_known_key(&candidate).then_some(candidate)
}
fn key_alias_primary(name: &str) -> &str {
    match name {
        "KEY_HANGUEL" => "KEY_HANGEUL", "KEY_SCREENLOCK" => "KEY_COFFEE", "KEY_BRIGHTNESS_ZERO" => "KEY_BRIGHTNESS_AUTO", "KEY_WIMAX" => "KEY_WWAN", _ => name, }
}
pub fn parse_custom_chord(text: &str) -> Option<Vec<String>> {
    let keys: Vec<String> = text.split('+').map(parse_custom_key).collect::<Option<Vec<_>>>()?;
    if !(2..=4).contains(&keys.len()) {
        return None;
    }
    let unique: BTreeSet<String> = keys.iter().map(|key| key_alias_primary(key).to_owned()).collect();
    (unique.len() == keys.len()).then_some(keys)
}
pub type Bindings = BTreeMap<Control, Action>;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layers {
    pub base: Bindings,
    pub overlay: Bindings,
    pub osk: Bindings,
    #[serde(default = "navigation_defaults")]
    pub navigation: Bindings, }
impl Layers {
    pub fn get(&self, layer: LayerId) -> &Bindings {
        match layer {
            LayerId::Base => &self.base, LayerId::Overlay => &self.overlay, LayerId::Osk => &self.osk, LayerId::Navigation => &self.navigation, }
    }
    pub fn get_mut(&mut self, layer: LayerId) -> &mut Bindings {
        match layer {
            LayerId::Base => &mut self.base, LayerId::Overlay => &mut self.overlay, LayerId::Osk => &mut self.osk, LayerId::Navigation => &mut self.navigation, }
    }
}
impl Default for Layers {
    fn default() -> Self {
        Layers {
            base: base_defaults(), overlay: overlay_defaults(), osk: osk_defaults(), navigation: navigation_defaults(), }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamepadConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub swap_ab: bool,
    #[serde(default = "default_deadzone")]
    pub deadzone: f32,
    #[serde(default = "default_mode_chord")]
    pub mode_chord: Vec<Control>,
    #[serde(default = "default_control_center_chord")]
    pub control_center_chord: Vec<Control>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub app_overrides: BTreeMap<String, AppOverrideMode>,
    pub layers: Layers, }
fn default_version() -> u32 {
    VERSION
}
fn default_deadzone() -> f32 {
    DEFAULT_DEADZONE
}
fn default_mode_chord() -> Vec<Control> {
    vec![Control::Mode, Control::Select]
}
fn default_control_center_chord() -> Vec<Control> {
    vec![Control::Mode, Control::Start]
}
fn same_chord_pair(a: &[Control], b: &[Control]) -> bool {
    a.len() == 2
        && b.len() == 2
        && ((a[0] == b[0] && a[1] == b[1]) || (a[0] == b[1] && a[1] == b[0]))
}
fn validate_chord(name: &str, chord: &[Control], errors: &mut Vec<String>) {
    if chord.len() != 2 {
        errors.push(format!( "{name}: expected exactly two buttons, found {}", chord.len()
        ));
        return;
    }
    for control in chord {
        if control.is_axis_derived() {
            errors.push(format!( "{name}: control '{}' is stick/hat/trigger-derived and cannot be used in a chord", control.key()
            ));
        }
    }
    if chord[0] == chord[1] {
        errors.push(format!("{name}: the two buttons must differ"));
    }
}
impl Default for GamepadConfig {
    fn default() -> Self {
        GamepadConfig {
            version: VERSION, swap_ab: false, deadzone: DEFAULT_DEADZONE, mode_chord: default_mode_chord(), control_center_chord: default_control_center_chord(), app_overrides: BTreeMap::new(), layers: Layers::default(),
        }
    }
}
fn hold(key: &str) -> Action {
    Action::Key {
        key: key.to_owned(), behavior: KeyBehavior::Hold, }
}
fn key(key: &str, behavior: KeyBehavior) -> Action {
    Action::Key {
        key: key.to_owned(), behavior, }
}
fn mouse(button: MouseButton) -> Action {
    Action::MouseButton { button }
}
fn scroll(axis: ScrollAxis, direction: i8) -> Action {
    Action::Scroll { axis, direction }
}
fn osk(input: OskVerb) -> Action {
    Action::OskInput {
        input, fallback: None, }
}
fn osk_fallback(input: OskVerb, fallback: OskVerb) -> Action {
    Action::OskInput {
        input, fallback: Some(fallback), }
}
fn home_recents() -> Action {
    Action::HomeRecents {
        long_ms: HOME_LONG_MS, }
}
fn focus(input: FocusVerb) -> Action {
    Action::Focus { input }
}
fn shared_defaults(map: &mut Bindings, mode: Action) {
    for control in [ Control::RightStickUp, Control::RightStickDown, Control::RightStickLeft, Control::RightStickRight, ] {
        map.insert(control, Action::Pointer);
    }
    map.insert(Control::Lb, mouse(MouseButton::Left));
    map.insert(Control::Rb, mouse(MouseButton::Right));
    map.insert(Control::R3, mouse(MouseButton::Middle));
    map.insert(Control::Lt, Action::SlowPointer);
    map.insert(Control::L3, Action::OskToggle);
    map.insert(Control::Mode, mode);
}
fn with_shared(mut map: Bindings, mode: Action) -> Bindings {
    shared_defaults(&mut map, mode);
    map
}
fn navigation_defaults() -> Bindings {
    with_shared( BTreeMap::from([ (Control::A, focus(FocusVerb::Back)), (Control::B, focus(FocusVerb::Accept)), (Control::X, focus(FocusVerb::Delete)), (Control::Y, focus(FocusVerb::Menu)),
            (Control::DpadUp, focus(FocusVerb::Up)), (Control::DpadDown, focus(FocusVerb::Down)), (Control::DpadLeft, focus(FocusVerb::Left)), (Control::DpadRight, focus(FocusVerb::Right)),
            (Control::LeftStickUp, focus(FocusVerb::Up)), (Control::LeftStickDown, focus(FocusVerb::Down)), (Control::LeftStickLeft, focus(FocusVerb::Left)), (Control::LeftStickRight, focus(FocusVerb::Right)),
            (Control::Rt, Action::None), (Control::Select, focus(FocusVerb::Back)), (Control::Start, focus(FocusVerb::Accept)), ]), home_recents(), )
}
fn base_defaults() -> Bindings {
    with_shared( BTreeMap::from([ (Control::A, hold("KEY_K")), (Control::B, hold("KEY_L")), (Control::X, hold("KEY_J")), (Control::Y, hold("KEY_I")), (Control::DpadUp, scroll(ScrollAxis::Vertical, 1)),
            (Control::DpadDown, scroll(ScrollAxis::Vertical, -1)), (Control::DpadLeft, scroll(ScrollAxis::Horizontal, -1)), (Control::DpadRight, scroll(ScrollAxis::Horizontal, 1)), (Control::LeftStickUp, hold("KEY_UP")),
            (Control::LeftStickDown, hold("KEY_DOWN")), (Control::LeftStickLeft, hold("KEY_LEFT")), (Control::LeftStickRight, hold("KEY_RIGHT")), ( Control::Rt, Action::HoldLayer {
                    layer: LayerId::Overlay, }, ), (Control::Select, hold("KEY_ESC")), (Control::Start, hold("KEY_ENTER")), ]), home_recents(), )
}
fn overlay_defaults() -> Bindings {
    let mut map = with_shared( BTreeMap::from([ (Control::A, key("KEY_LEFTCTRL", KeyBehavior::Latch)), (Control::B, key("KEY_LEFTALT", KeyBehavior::Latch)), (Control::X, key("KEY_LEFTSHIFT", KeyBehavior::Latch)),
            (Control::Y, key("KEY_ESC", KeyBehavior::Latch)), (Control::DpadUp, hold("KEY_PAGEUP")), (Control::DpadDown, hold("KEY_PAGEDOWN")), (Control::DpadLeft, hold("KEY_HOME")),
            (Control::DpadRight, hold("KEY_END")), (Control::LeftStickUp, hold("KEY_VOLUMEUP")), (Control::LeftStickDown, hold("KEY_VOLUMEDOWN")), (Control::LeftStickLeft, hold("KEY_BRIGHTNESSDOWN")),
            (Control::LeftStickRight, hold("KEY_BRIGHTNESSUP")), (Control::Rt, Action::None), (Control::Select, hold("KEY_F11")), ( Control::Start, Action::Chord {
                    keys: vec!["KEY_LEFTALT".into(), "KEY_ENTER".into()], }, ), ]), key("KEY_LEFTMETA", KeyBehavior::Latch), );
    map.insert(Control::L3, key("KEY_MUTE", KeyBehavior::Tap));
    map
}
fn osk_defaults() -> Bindings {
    let mut map = with_shared( BTreeMap::from([ (Control::A, osk(OskVerb::Dismiss)), (Control::B, osk(OskVerb::Select)), (Control::X, osk(OskVerb::Backspace)), (Control::Y, osk(OskVerb::Space)),
            (Control::DpadUp, osk(OskVerb::Up)), (Control::DpadDown, osk(OskVerb::Down)), (Control::DpadLeft, osk(OskVerb::Left)), (Control::DpadRight, osk(OskVerb::Right)), (Control::LeftStickUp, hold("KEY_UP")),
            (Control::LeftStickDown, hold("KEY_DOWN")), (Control::LeftStickLeft, hold("KEY_LEFT")), (Control::LeftStickRight, hold("KEY_RIGHT")), ( Control::Rt, osk_fallback(OskVerb::CandidateNext, OskVerb::Space), ),
            (Control::Select, osk(OskVerb::Dismiss)), (Control::Start, osk(OskVerb::Enter)), ]), home_recents(), );
    map.insert( Control::Lt, osk_fallback(OskVerb::CandidatePrev, OskVerb::Shift), );
    map
}
static NO_ACTION: Action = Action::None;
impl GamepadConfig {
    pub fn action(&self, layer: LayerId, control: Control) -> &Action {
        self.layers.get(layer).get(&control).unwrap_or(&NO_ACTION)
    }
    pub fn set_action(&mut self, layer: LayerId, control: Control, action: Action) {
        self.layers.get_mut(layer).insert(control, action);
    }
    pub fn normalized(mut self) -> Self {
        for layer in [LayerId::Base, LayerId::Overlay, LayerId::Osk] {
            let bindings = self.layers.get_mut(layer);
            for control in Control::ALL {
                bindings.entry(control).or_insert_with(|| {
                    if control.is_right_stick() {
                        Action::Pointer
                    } else {
                        Action::None
                    }
                });
            }
        }
        let provided = std::mem::take(&mut self.layers.navigation);
        let mut navigation = navigation_defaults();
        for (control, action) in provided {
            navigation.insert(control, action);
        }
        self.layers.navigation = navigation;
        for layer in LayerId::ALL {
            for action in self.layers.get_mut(layer).values_mut() {
                match action {
                    Action::Key { key, .. } => {
                        if let Some(canonical) = parse_custom_key(key) {
                            *key = canonical;
                        }
                    }
                    Action::Chord { keys } => {
                        for key in keys.iter_mut() {
                            if let Some(canonical) = parse_custom_key(key) {
                                *key = canonical;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        self
    }
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.version != VERSION {
            errors.push(format!( "version: unsupported config version {} (expected {VERSION})", self.version
            ));
        }
        if !self.deadzone.is_finite() || !(0.0..1.0).contains(&self.deadzone) {
            errors.push(format!( "deadzone: {} is out of range (expected 0.0 to less than 1.0)", self.deadzone
            ));
        }
        validate_chord("mode_chord", &self.mode_chord, &mut errors);
        validate_chord( "control_center_chord", &self.control_center_chord, &mut errors, );
        if same_chord_pair(&self.mode_chord, &self.control_center_chord) {
            errors.push("control_center_chord must differ from mode_chord".into());
        }
        for app_id in self.app_overrides.keys() {
            if app_id.is_empty() {
                errors.push("app_overrides: app_id must not be empty".into());
            }
            if app_id.len() > 256 {
                errors.push("app_overrides: app_id too long".into());
            }
        }
        for layer in LayerId::ALL {
            for (control, action) in self.layers.get(layer) {
                let context = format!("layers.{}.{}", layer.key(), control.key());
                match action {
                    Action::None
                    | Action::SlowPointer
                    | Action::OskToggle
                    | Action::AppDrawer
                    | Action::ControlCenter
                    | Action::Home
                    | Action::Recents
                    | Action::NavInput { .. }
                    | Action::Focus { .. } => {}
                    Action::Pointer => {
                        if !control.is_right_stick() {
                            errors.push(format!( "{context}: pointer action is only valid on right_stick_up/down/left/right"
                            ));
                        }
                    }
                    Action::Key { key, .. } => {
                        if parse_custom_key(key).is_none() {
                            errors.push(format!("{context}: unknown key '{key}'"));
                        }
                    }
                    Action::Chord { keys } => {
                        if !(2..=4).contains(&keys.len()) {
                            errors.push(format!("{context}: a chord needs 2 to 4 keys"));
                        }
                        let mut seen = BTreeSet::new();
                        for key in keys {
                            let canonical = parse_custom_key(key);
                            if canonical.is_none() {
                                errors.push(format!("{context}: unknown key '{key}'"));
                            }
                            if let Some(canonical) = canonical
                                && !seen.insert(key_alias_primary(&canonical).to_owned())
                            {
                                errors.push(format!( "{context}: key '{key}' appears twice in the chord"
                                ));
                            }
                        }
                    }
                    Action::MouseButton { .. } => {}
                    Action::Scroll { direction, .. } => {
                        if !matches!(direction, -1 | 1) {
                            errors.push(format!("{context}: scroll direction must be 1 or -1"));
                        }
                    }
                    Action::HoldLayer { layer: target } => {
                        if layer != LayerId::Base || *target != LayerId::Overlay {
                            errors.push(format!( "{context}: hold_layer is only allowed in the base layer and must target \"overlay\""
                            ));
                        }
                    }
                    Action::OskInput { input, fallback } => {
                        if let Some(fallback) = fallback {
                            if !matches!(input, OskVerb::CandidatePrev | OskVerb::CandidateNext) {
                                errors.push(format!( "{context}: a fallback is only allowed on candidate_prev or candidate_next"
                                ));
                            }
                            if !matches!(fallback, OskVerb::Shift | OskVerb::Space) {
                                errors.push(format!( "{context}: the fallback must be shift or space"
                                ));
                            }
                            if fallback == input {
                                errors.push(format!( "{context}: the fallback must differ from the input"
                                ));
                            }
                        }
                    }
                    Action::HomeRecents { long_ms } => {
                        if !(100..=5000).contains(long_ms) {
                            errors.push(format!( "{context}: long_ms {long_ms} is out of range (100..=5000)"
                            ));
                        }
                    }
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
    pub fn to_pretty(&self) -> Result<String, String> {
        let normalized = self.clone().normalized();
        normalized.validate().map_err(|errors| errors.join("; "))?;
        let mut text = serde_json::to_string_pretty(&normalized).map_err(|error| format!("could not encode layout: {error}"))?;
        text.push('\n');
        if text.len() > MAX_BYTES {
            return Err(format!( "layout is too large ({} bytes, limit {MAX_BYTES})", text.len()
            ));
        }
        Ok(text)
    }
}
fn config_root(xdg: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    xdg.map(PathBuf::from).filter(|path| path.is_absolute()).or_else(|| {
            home.map(PathBuf::from).filter(|path| path.is_absolute()).map(|home| home.join(".config"))
        })
}
pub fn config_path() -> Option<PathBuf> {
    config_root( std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME"), ).map(|root| root.join("denial/gamepad.json"))
}
pub enum Load {
    Found(GamepadConfig), Missing, Invalid(String), }
fn raw_version(raw: &Value) -> Result<u32, String> {
    let Some(value) = raw.get("version") else {
        return Err("missing integer field 'version'".into());
    };
    let version = value.as_u64().ok_or("version must be an integer")?;
    let version = u32::try_from(version).map_err(|_| "version out of range")?;
    if !(OLDEST_VERSION..=VERSION).contains(&version) {
        return Err(format!("unsupported config version {version}"));
    }
    Ok(version)
}
fn check_raw_version_and_fields(raw: &Value, version: u32) -> Result<(), String> {
    if version < 5 && raw.get("control_center_chord").is_some() {
        return Err("control_center_chord requires version 5".into());
    }
    if version < 4 && raw.get("app_overrides").is_some() {
        return Err("app_overrides requires version 4".into());
    }
    let Some(layers) = raw.get("layers").and_then(Value::as_object) else {
        return Ok(());
    };
    if version < 2 && layers.contains_key("navigation") {
        return Err("layers.navigation requires version 2".into());
    }
    for (layer_name, layer) in layers {
        let Some(bindings) = layer.as_object() else {
            continue;
        };
        for (control_name, action) in bindings {
            if version < 3
                && matches!( control_name.as_str(), "right_stick_up"
                        | "right_stick_down"
                        | "right_stick_left"
                        | "right_stick_right"
                )
            {
                return Err(format!( "layers.{layer_name}: control '{control_name}' requires version 3"
                ));
            }
            let Some(obj) = action.as_object() else {
                continue;
            };
            let ty = obj.get("type").and_then(Value::as_str);
            if ty == Some("pointer") && version < 3 {
                return Err(format!( "layers.{layer_name}.{control_name}: pointer action requires version 3"
                ));
            }
            if ty == Some("focus") && version < 2 {
                return Err(format!( "layers.{layer_name}.{control_name}: focus action requires version 2"
                ));
            }
            if matches!(ty, Some("app_drawer" | "control_center")) && version < 5 {
                return Err(format!( "layers.{layer_name}.{control_name}: {} action requires version 5", ty.unwrap_or_default()
                ));
            }
            let allowed: &[&str] = match ty {
                Some("none")
                | Some("slow_pointer")
                | Some("pointer")
                | Some("osk_toggle")
                | Some("app_drawer")
                | Some("control_center")
                | Some("home")
                | Some("recents") => &["type"], Some("key") => &["type", "key", "behavior"], Some("chord") => &["type", "keys"], Some("mouse_button") => &["type", "button"],
                Some("scroll") => &["type", "axis", "direction"], Some("hold_layer") => &["type", "layer"], Some("osk_input") => &["type", "input", "fallback"], Some("nav_input") | Some("focus") => &["type", "input"],
                Some("home_recents") => &["type", "long_ms"], _ => continue, };
            for field in obj.keys() {
                if !allowed.contains(&field.as_str()) {
                    return Err(format!( "layers.{layer_name}.{control_name}: unknown field '{field}' for action '{}'", ty.unwrap_or_default()
                    ));
                }
            }
        }
    }
    Ok(())
}
pub fn parse_json(text: &str) -> Result<GamepadConfig, String> {
    if text.len() > MAX_BYTES {
        return Err(format!( "config is too large ({} bytes, limit {MAX_BYTES})", text.len()
        ));
    }
    let raw: Value =
        serde_json::from_str(text).map_err(|error| format!("invalid JSON: {error}"))?;
    let file_version = raw_version(&raw)?;
    check_raw_version_and_fields(&raw, file_version)?;
    let mut config: GamepadConfig =
        serde_json::from_value(raw).map_err(|error| format!("invalid JSON: {error}"))?;
    let legacy_collision =
        file_version < 5 && same_chord_pair(&config.mode_chord, &config.control_center_chord);
    config.version = VERSION;
    if legacy_collision {
        config.control_center_chord = vec![Control::Select, Control::Start];
    }
    let config = config.normalized();
    config.validate().map_err(|errors| errors.join("; "))?;
    Ok(config)
}
pub fn load_file(path: &Path) -> Load {
    match fs::metadata(path) {
        Ok(meta) if meta.len() > MAX_BYTES as u64 => {
            return Load::Invalid(format!( "{}: file is too large ({} bytes, limit {MAX_BYTES})", path.display(), meta.len()
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Load::Missing, Err(error) => return Load::Invalid(format!("{}: {error}", path.display())), }
    match fs::read_to_string(path) {
        Ok(text) => match parse_json(&text) {
            Ok(config) => Load::Found(config), Err(error) => Load::Invalid(format!("{}: {error}", path.display())), }, Err(error) => Load::Invalid(format!("{}: {error}", path.display())), }
}
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let Some(name) = path.file_name() else {
        return Err(format!("{}: not a file path", path.display()));
    };
    let nonce = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!( ".{}.{}.{}.tmp", name.to_string_lossy(), std::process::id(), nonce
    ));
    let written = (|| -> io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if let Ok(meta) = fs::metadata(path) {
            let _ = file.set_permissions(meta.permissions());
        }
        drop(file);
        fs::rename(&temp, path)
    })();
    if let Err(error) = written {
        let _ = fs::remove_file(&temp);
        return Err(format!("{}: {error}", path.display()));
    }
    Ok(())
}
pub fn backup_file(path: &Path) -> Result<(), String> {
    let backup = path.with_extension("json.invalid");
    match fs::copy(path, &backup) {
        Ok(_) => Ok(()), Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()), Err(error) => Err(format!("{}: {error}", backup.display())), }
}
pub fn save_file(path: &Path, config: &GamepadConfig) -> Result<(), String> {
    let text = config.to_pretty()?;
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    write_atomic(path, &text)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn temp_path(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("denial-gamepad-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        dir.join("gamepad.json")
    }
    #[test]
    fn defaults_round_trip_and_minimal_migration() {
        let config = GamepadConfig::default();
        assert_eq!(config.version, VERSION);
        assert!(!config.swap_ab);
        assert_eq!(config.deadzone, DEFAULT_DEADZONE);
        assert_eq!(config.mode_chord, vec![Control::Mode, Control::Select]);
        assert_eq!( config.control_center_chord, vec![Control::Mode, Control::Start] );
        assert!(config.validate().is_ok());
        for layer in LayerId::ALL {
            assert_eq!(config.layers.get(layer).len(), 25);
            for control in [Control::Lb, Control::Rb, Control::R3] {
                assert!(matches!( config.action(layer, control), Action::MouseButton { .. } ));
            }
            for control in [ Control::RightStickUp, Control::RightStickDown, Control::RightStickLeft, Control::RightStickRight, ] {
                assert_eq!(*config.action(layer, control), Action::Pointer);
            }
        }
        assert_eq!(*config.action(LayerId::Base, Control::A), hold("KEY_K"));
        assert_eq!( *config.action(LayerId::Base, Control::Rt), Action::HoldLayer { layer: LayerId::Overlay } );
        assert_eq!( *config.action(LayerId::Overlay, Control::Mode), key("KEY_LEFTMETA", KeyBehavior::Latch) );
        assert_eq!( *config.action(LayerId::Osk, Control::Lt), osk_fallback(OskVerb::CandidatePrev, OskVerb::Shift) );
        assert_eq!( *config.action(LayerId::Navigation, Control::A), focus(FocusVerb::Back) );
        let text = config.to_pretty().unwrap();
        for needle in [ "\"version\": 5", "\"control_center_chord\"", "\"navigation\"", "\"type\": \"pointer\"", ] {
            assert!(text.contains(needle), "{needle}");
        }
        assert_eq!(parse_json(&text).unwrap(), config);
        let minimal = parse_json( r#"{"version":1,"layers":{"base":{"a":{"type":"none"}},"overlay":{},"osk":{}}}"#, ).unwrap();
        assert_eq!(*minimal.action(LayerId::Base, Control::A), Action::None);
        assert_eq!( *minimal.action(LayerId::Base, Control::LeftStickUp), Action::None );
        assert_eq!( *minimal.action(LayerId::Base, Control::RightStickUp), Action::Pointer );
        assert_eq!(Control::face_bottom(true), Control::B);
        assert_eq!(Control::face_right(true), Control::A);
        assert_eq!(Control::A.physical(true), "Physical right · BTN_EAST");
        assert_eq!(Control::X.physical(true), "Physical left · BTN_NORTH");
    }
    #[test]
    fn v5_actions_legacy_migration_and_rejections() {
        let text = r#"{
            "version": 5,
            "control_center_chord": ["start", "mode"],
            "app_overrides": {"org.eden.Eden": "mk", "com.valvesoftware.Steam": "passthrough"},
            "layers": {
                "base": {"a": {"type": "app_drawer"}},
                "overlay": {"b": {"type": "control_center"}},
                "osk": {"a": {"type": "app_drawer"}},
                "navigation": {"a": {"type": "control_center"}, "b": {"type": "app_drawer"}}
            }
        }"#;
        let config = parse_json(text).unwrap();
        assert_eq!(config.version, VERSION);
        assert_eq!( config.control_center_chord, vec![Control::Start, Control::Mode] );
        assert_eq!(config.app_overrides.len(), 2);
        assert_eq!(*config.action(LayerId::Base, Control::A), Action::AppDrawer);
        assert_eq!( *config.action(LayerId::Navigation, Control::A), Action::ControlCenter );
        let written = config.to_pretty().unwrap();
        assert!(written.contains("\"version\": 5"));
        assert_eq!(parse_json(&written).unwrap(), config);
        let legacy = parse_json(r#"{"version":2,"mode_chord":["start","mode"],"layers":{"base":{},"overlay":{},"osk":{}}}"#).unwrap();
        assert_eq!(legacy.mode_chord, vec![Control::Start, Control::Mode]);
        assert_eq!( legacy.control_center_chord, vec![Control::Select, Control::Start] );
        assert!(legacy.validate().is_ok());
        for bad in [ r#"{"version":5,"mode_chord":["mode","start"],"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"version":4,"layers":{"base":{"a":{"type":"app_drawer"}},"overlay":{},"osk":{}}}"#,
            r#"{"version":4,"layers":{"base":{"a":{"type":"control_center"}},"overlay":{},"osk":{}}}"#, r#"{"version":4,"control_center_chord":["mode","start"],"layers":{"base":{},"overlay":{},"osk":{}}}"#,
            r#"{"version":3,"app_overrides":{"a":"mk"},"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"version":5,"control_center_chord":["mode","select"],"layers":{"base":{},"overlay":{},"osk":{}}}"#,
            r#"{"version":5,"control_center_chord":["mode","mode"],"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"version":5,"control_center_chord":["mode"],"layers":{"base":{},"overlay":{},"osk":{}}}"#,
            r#"{"version":5,"mode_chord":["lt","rt"],"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"version":5,"control_center_chord":["dpad_up","mode"],"layers":{"base":{},"overlay":{},"osk":{}}}"#,
            r#"{"version":5,"layers":{"base":{"a":{"type":"chord","keys":["KEY_HANGEUL","KEY_HANGUEL"]}},"overlay":{},"osk":{}}}"#, r#"{"version":5,"app_overrides":{"":"mk"},"layers":{"base":{},"overlay":{},"osk":{}}}"#,
            r#"{"version":5,"app_overrides":{"a":"auto"},"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"version":5,"app_overrides":[],"layers":{"base":{},"overlay":{},"osk":{}}}"#,
            r#"{"version":6,"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"layers":{"base":{},"overlay":{},"osk":{}}}"#, r#"{"version":1,"layers":{"base":{},"overlay":{},"osk":{}},"bogus":1}"#,
            r#"{"version":1,"layers":{"base":{"nope":{"type":"home"}},"overlay":{},"osk":{}}}"#, r#"{"version":1,"layers":{"base":{"a":{"type":"warp"}},"overlay":{},"osk":{}}}"#,
            r#"{"version":1,"layers":{"base":{"a":{"type":"key"}},"overlay":{},"osk":{}}}"#, r#"{"version":1,"layers":{"base":{"a":{"type":"key","key":"KEY_K","bogus":1}},"overlay":{},"osk":{}}}"#,
            r#"{"version":2,"layers":{"base":{"a":{"type":"pointer"}},"overlay":{},"osk":{}}}"#, r#"{"version":2,"layers":{"base":{"right_stick_up":{"type":"none"}},"overlay":{},"osk":{}}}"#,
            r#"{"version":1,"layers":{"base":{"a":{"type":"focus","input":"up"}},"overlay":{},"osk":{}}}"#, r#"{"version":1,"layers":{"base":{},"overlay":{}}}"#, ] {
            assert!(parse_json(bad).is_err(), "{bad}");
        }
        assert!(valid_app_id("org.eden.Eden"));
        assert!(!valid_app_id(""));
        assert!(!valid_app_id(&"x".repeat(257)));
        let mut invalid = GamepadConfig::default();
        invalid.app_overrides.insert(String::new(), AppOverrideMode::Mk);
        assert!(invalid.validate().is_err());
        invalid.app_overrides.clear();
        invalid.app_overrides.insert("x".repeat(257), AppOverrideMode::Mk);
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn chords_keys_validation_and_summaries() {
        assert_eq!(key_count(), 246);
        for def in keys() {
            assert_eq!(parse_custom_key(def.name).as_deref(), Some(def.name));
        }
        for (typed, expected) in [ ("minus", "KEY_MINUS"), ("KEY_EQUAL", "KEY_EQUAL"), ("f13", "KEY_F13"), ("key_playpause", "KEY_PLAYPAUSE"), ("micmute", "KEY_MICMUTE"), ("kpenter", "KEY_KPENTER"), ] {
            assert_eq!(parse_custom_key(typed).as_deref(), Some(expected));
        }
        for pair in [ "KEY_HANGEUL+KEY_HANGUEL", "KEY_SCREENLOCK+KEY_COFFEE", "KEY_BRIGHTNESS_AUTO+KEY_BRIGHTNESS_ZERO", "KEY_WWAN+KEY_WIMAX", ] {
            assert!(parse_custom_chord(pair).is_none(), "{pair}");
        }
        assert_eq!( parse_custom_chord("KEY_LEFTALT + key_enter").unwrap(), vec!["KEY_LEFTALT", "KEY_ENTER"] );
        assert_eq!(CHORD_CONTROLS.len(), 11);
        for control in Control::ALL {
            assert_eq!( control.is_chord_button(), CHORD_CONTROLS.contains(&control), "{}", control.key() );
        }
        let expected = |config: &GamepadConfig, needle: &str| {
            let errors = config.validate().unwrap_err();
            assert!( errors.iter().any(|error| error.contains(needle)), "{needle}: {errors:?}" );
        };
        let mut config = GamepadConfig {
            version: 2,..GamepadConfig::default()
        };
        expected(&config, "unsupported config version");
        let mut config = GamepadConfig {
            deadzone: 1.0,..GamepadConfig::default()
        };
        expected(&config, "deadzone");
        config.deadzone = 0.0;
        assert!(config.validate().is_ok());
        config.mode_chord = vec![Control::Mode];
        expected(&config, "exactly two buttons");
        config.mode_chord = vec![Control::Mode, Control::Mode];
        expected(&config, "must differ");
        config.mode_chord = vec![Control::Lt, Control::Rt];
        expected(&config, "cannot be used in a chord");
        config.mode_chord = vec![Control::DpadUp, Control::DpadDown];
        expected(&config, "cannot be used in a chord");
        config.mode_chord = vec![Control::LeftStickUp, Control::Select];
        expected(&config, "cannot be used in a chord");
        config.mode_chord = vec![Control::Select, Control::Mode];
        assert!(config.validate().is_ok());
        config.control_center_chord = vec![Control::Mode, Control::Select];
        expected(&config, "control_center_chord must differ from mode_chord");
        config.control_center_chord = vec![Control::Lt, Control::Rt];
        expected(&config, "cannot be used in a chord");
        config.control_center_chord = vec![Control::L3, Control::R3];
        assert!(config.validate().is_ok());
        config.set_action( LayerId::Base, Control::A, key("KEY_NOT_REAL", KeyBehavior::Hold), );
        expected(&config, "unknown key");
        config.set_action( LayerId::Base, Control::A, Action::Chord {
                keys: vec!["KEY_LEFTALT".into()], }, );
        expected(&config, "2 to 4 keys");
        config.set_action( LayerId::Base, Control::A, Action::Chord {
                keys: vec!["KEY_LEFTALT".into(), "KEY_LEFTALT".into()], }, );
        expected(&config, "appears twice");
        config.set_action(LayerId::Base, Control::A, scroll(ScrollAxis::Vertical, 0));
        expected(&config, "scroll direction");
        config.set_action(LayerId::Base, Control::A, Action::Pointer);
        expected(&config, "pointer action is only valid");
        config.set_action( LayerId::Overlay, Control::A, Action::HoldLayer {
                layer: LayerId::Overlay, }, );
        expected(&config, "only allowed in the base layer");
        config.set_action( LayerId::Base, Control::A, osk_fallback(OskVerb::CandidatePrev, OskVerb::Up), );
        expected(&config, "fallback must be shift or space");
        config.set_action( LayerId::Base, Control::A, Action::HomeRecents { long_ms: 50 }, );
        expected(&config, "long_ms");
        let mut noncanonical = parse_json(r#"{"version":5,"layers":{"base":{"a":{"type":"key","key":"minus"}},"overlay":{},"osk":{}}}"#).unwrap();
        assert_eq!( *noncanonical.action(LayerId::Base, Control::A), key("KEY_MINUS", KeyBehavior::Hold) );
        noncanonical.set_action(LayerId::Base, Control::A, Action::None);
        assert_eq!(Action::None.summary(), "Unassigned");
        assert_eq!( Action::HomeRecents { long_ms: 500 }.summary(), "Home (hold: Recents)" );
        assert_eq!(Action::Pointer.summary(), "Pointer");
    }
    #[test]
    fn files_backup_and_roots() {
        let path = temp_path("files");
        assert!(matches!(load_file(&path), Load::Missing));
        let config = GamepadConfig::default();
        save_file(&path, &config).unwrap();
        assert!(matches!(load_file(&path), Load::Found(found) if found == config));
        let backup = path.with_extension("json.invalid");
        fs::write(&path, "not json").unwrap();
        backup_file(&path).unwrap();
        assert_eq!(fs::read_to_string(&backup).unwrap(), "not json");
        assert!(matches!(load_file(&path), Load::Invalid(_)));
        fs::write(&path, "x".repeat(MAX_BYTES + 1)).unwrap();
        assert!(matches!(load_file(&path), Load::Invalid(_)));
        assert!(parse_json(&" ".repeat(MAX_BYTES + 1)).is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
        assert_eq!( config_root(Some("/xdg".into()), Some("/home/u".into())), Some(PathBuf::from("/xdg")) );
        assert_eq!( config_root(Some("relative".into()), Some("/home/u".into())), Some(PathBuf::from("/home/u/.config")) );
        assert_eq!(config_root(None, Some("relative".into())), None);
        assert_eq!(config_root(None, None), None);
    }
    #[test]
    fn migrations_v2_v3_and_atomic_backup() {
        let v2 = parse_json(r#"{"version":2,"layers":{"base":{},"overlay":{},"osk":{},"navigation":{"a":{"type":"focus","input":"accept"}}}}"#).unwrap();
        assert_eq!(*v2.action(LayerId::Navigation, Control::A), focus(FocusVerb::Accept));
        assert_eq!(*v2.action(LayerId::Navigation, Control::DpadUp), focus(FocusVerb::Up));
        assert_eq!(*v2.action(LayerId::Navigation, Control::Mode), home_recents());
        let v3 = parse_json(r#"{"version":3,"layers":{"base":{"right_stick_up":{"type":"none"},"right_stick_down":{"type":"pointer"}},"overlay":{},"osk":{}}}"#).unwrap();
        assert_eq!(*v3.action(LayerId::Base, Control::RightStickUp), Action::None);
        assert_eq!(*v3.action(LayerId::Base, Control::RightStickDown), Action::Pointer);
        assert_eq!(*v3.action(LayerId::Base, Control::RightStickLeft), Action::Pointer);
        assert_eq!(*v3.action(LayerId::Base, Control::A), hold("KEY_K"));
        assert!(v3.validate().is_ok());
        assert!(parse_json(r#"{"version":2,"layers":{"base":{"right_stick_up":{"type":"none"}},"overlay":{},"osk":{}}}"#).is_err());
        assert!(parse_json(r#"{"version":2,"layers":{"base":{"a":{"type":"pointer"}},"overlay":{},"osk":{}}}"#).is_err());
        assert!(parse_json(r#"{"version":1,"layers":{"navigation":{}}}"#).is_err());
        let path = temp_path("atomic");
        write_atomic(&path, "first").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first");
        fs::write(&path, "not json").unwrap();
        assert!(matches!(load_file(&path), Load::Invalid(_)));
        backup_file(&path).unwrap();
        assert_eq!(fs::read_to_string(path.with_extension("json.invalid")).unwrap(), "not json");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

}
