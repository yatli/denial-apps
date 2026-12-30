use super::parts::Fill;
use super::{Dialog, Layer, Settings};
use crate::gamepad::{
    self, Action, Control, FocusVerb, GamepadConfig, KeyBehavior, LayerId, Load, MouseButton, NavVerb, OskVerb, ScrollAxis, };
use denial_look_gpui::{Icon, color, island, say, solid};
use gpui::{
    Context, Div, Focusable, FontWeight, Image, ImageFormat, PathBuilder, PathPromptOptions, SharedString, Stateful, Task, Window, canvas, div, img, point, prelude::*, px, };
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
const CONTROLLER_SVG: &[u8] = include_bytes!("../../assets/xbox-controller.svg");
static CONTROLLER_IMAGE: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::SVG, CONTROLLER_SVG.to_vec())));
const CANVAS_WIDTH: f32 = 504.;
const CANVAS_HEIGHT: f32 = 339.;
const LABEL_COLUMN_WIDTH: f32 = 160.;
const LEADER_GUTTER: f32 = 44.;
const COMPOSITE_WIDTH: f32 = LABEL_COLUMN_WIDTH * 2.0 + LEADER_GUTTER * 2.0 + CANVAS_WIDTH;
const CONTROLLER_LEFT: f32 = LABEL_COLUMN_WIDTH + LEADER_GUTTER;
const COMPOSITE_HEIGHT: f32 = 460.;
const CONTROLLER_TOP: f32 = (COMPOSITE_HEIGHT - CANVAS_HEIGHT) / 2.0;
const LABEL_HEIGHT: f32 = 30.;
const LABEL_MARGIN: f32 = 14.;
const LEADER_SLOPE_K: f32 = 0.55;
const LEFT_LABEL_ORDER: [Control; 13] = [ Control::Lt, Control::Lb, Control::Mode, Control::Select, Control::LeftStickUp, Control::LeftStickRight, Control::L3, Control::LeftStickLeft, Control::LeftStickDown,
    Control::DpadUp, Control::DpadLeft, Control::DpadRight, Control::DpadDown, ];
const RIGHT_LABEL_ORDER: [Control; 12] = [ Control::Rt, Control::Rb, Control::Start, Control::Y, Control::X, Control::RightStickUp, Control::B, Control::A, Control::RightStickRight, Control::R3, Control::RightStickLeft,
    Control::RightStickDown, ];
const HOTSPOTS: [(Control, f32, f32, f32, f32); 25] = [ (Control::Lt, 113., 33., 28., 31.), (Control::Rt, 363., 33., 28., 31.), (Control::Lb, 87., 70., 63., 28.), (Control::Rb, 350., 70., 65., 28.),
    (Control::Y, 374., 120., 36., 33.), (Control::X, 336., 153., 34., 29.), (Control::B, 411., 149., 34., 31.), (Control::A, 370., 182., 35., 30.), (Control::LeftStickUp, 96., 136., 24., 35.),
    (Control::LeftStickDown, 96., 191., 24., 39.), (Control::LeftStickLeft, 58., 169., 38., 24.), (Control::LeftStickRight, 120., 169., 38., 24.), (Control::L3, 96., 171., 24., 20.),
    (Control::DpadUp, 165., 207., 32., 32.), (Control::DpadDown, 165., 239., 32., 32.), (Control::DpadLeft, 144., 223., 21., 32.), (Control::DpadRight, 197., 223., 22., 32.),
    (Control::RightStickUp, 305., 207., 24., 33.), (Control::RightStickDown, 305., 260., 24., 15.), (Control::RightStickLeft, 274., 238., 31., 24.), (Control::RightStickRight, 329., 238., 36., 24.),
    (Control::R3, 305., 240., 24., 20.), (Control::Mode, 224., 145., 54., 44.), (Control::Select, 188., 159., 25., 19.), (Control::Start, 289., 160., 25., 18.), ];
const AUTOSAVE_DELAY: Duration = Duration::from_millis(400);
const DEADZONE_STEP: f32 = 0.01;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum GamepadFocus {
    Layer, Control(Control), SwapAb, ModeChord, ControlCenterChord, Deadzone, Override(usize), OverrideAdd, Reset, Import, Export, }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavDir {
    Up, Down, Left, Right, }
pub(super) struct Gamepad {
    config: GamepadConfig, loaded: bool, layer: LayerId, selected: Control, focus: GamepadFocus, focus_island: usize, focus_bounds: Rc<std::cell::RefCell<HashMap<GamepadFocus, gpui::Bounds<gpui::Pixels>>>>, dirty: bool,
    stored: bool, load_failed: bool, generation: u64, error: Option<String>, save_task: Option<Task<()>>, save_seq: u64, }
impl Default for Gamepad {
    fn default() -> Self {
        Gamepad {
            config: GamepadConfig::default(), loaded: false, layer: LayerId::Base, selected: Control::A, focus: GamepadFocus::Control(Control::A), focus_island: 1,
            focus_bounds: Rc::new(std::cell::RefCell::new(HashMap::new())), dirty: false, stored: false, load_failed: false, generation: 0, error: None, save_task: None, save_seq: 0, }
    }
}
fn persist_gamepad( config: &GamepadConfig, path: &std::path::Path, load_failed: bool, ) -> Result<(), String> {
    if load_failed {
        gamepad::backup_file(path)?;
    }
    gamepad::save_file(path, config)
}
impl Drop for Gamepad {
    fn drop(&mut self) {
        if self.dirty
            && let Some(path) = gamepad::config_path()
            && let Err(error) = persist_gamepad(&self.config, &path, self.load_failed)
        {
            eprintln!("settings: gamepad save failed: {error}");
        }
    }
}
enum MenuChoice {
    Set(Action), Key(KeyBehavior), Chord, }
fn key_behavior_title(behavior: KeyBehavior) -> &'static str {
    match behavior {
        KeyBehavior::Hold => "Hold key", KeyBehavior::Tap => "Tap key", KeyBehavior::Latch => "Toggle key", }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChordKind {
    Mode, ControlCenter, }
fn chord_label(chord: &[Control]) -> String {
    chord.iter().map(|control| diagram_label(*control)).collect::<Vec<_>>().join(" + ")
}
fn diagram_label(control: Control) -> &'static str {
    match control {
        Control::Select => "View", Control::Mode => "Guide", Control::Start => "Menu", _ => control.short_label(), }
}
fn physical_control(base: Control, swap_ab: bool) -> Control {
    if !swap_ab {
        return base;
    }
    match base {
        Control::A => Control::B, Control::B => Control::A, _ => base, }
}
fn is_highlighted_control(control: Control, selected: Control, focus: GamepadFocus) -> bool {
    control == selected || matches!(focus, GamepadFocus::Control(focused) if focused == control)
}
fn overlay_control_label(control: Control) -> &'static str {
    match control {
        Control::Lt => "LT", Control::Rt => "RT", Control::Lb => "LB", Control::Rb => "RB", Control::Y => "Y", Control::X => "X", Control::B => "B", Control::A => "A", Control::DpadUp => "D-pad up",
        Control::DpadDown => "D-pad down", Control::DpadLeft => "D-pad left", Control::DpadRight => "D-pad right", Control::LeftStickUp => "Left stick up", Control::LeftStickDown => "Left stick down",
        Control::LeftStickLeft => "Left stick left", Control::LeftStickRight => "Left stick right", Control::RightStickUp => "Right stick up", Control::RightStickDown => "Right stick down",
        Control::RightStickLeft => "Right stick left", Control::RightStickRight => "Right stick right", Control::L3 => "L3 click", Control::R3 => "R3 click", Control::Select => "View", Control::Mode => "Guide",
        Control::Start => "Menu", }
}
#[derive(Clone, Copy)]
struct LabelPlacement {
    control: Control, left: bool, y: f32, }
#[derive(Clone, Copy)]
struct LeaderSegment {
    control: Control, points: [[f32; 2]; 2], }
fn overlay_layout(swap_ab: bool) -> (Vec<LabelPlacement>, Vec<LeaderSegment>) {
    let top = LABEL_MARGIN + LABEL_HEIGHT / 2.0;
    let bottom = COMPOSITE_HEIGHT - LABEL_MARGIN - LABEL_HEIGHT / 2.0;
    let mut labels = Vec::new();
    let mut segments = Vec::new();
    for (order, left) in [ (LEFT_LABEL_ORDER.as_slice(), true), (RIGHT_LABEL_ORDER.as_slice(), false), ] {
        let count = order.len();
        let step = if count > 1 {
            (bottom - top) / (count - 1) as f32
        } else {
            0.0
        };
        let label_edge_x = if left {
            LABEL_COLUMN_WIDTH
        } else {
            CONTROLLER_LEFT + CANVAS_WIDTH + LEADER_GUTTER
        };
        for (index, &base) in order.iter().enumerate() {
            let &(_, rect_x, rect_y, rect_w, rect_h) = HOTSPOTS.iter().find(|entry| entry.0 == base).expect("label order names a hotspot control");
            let control = physical_control(base, swap_ab);
            let anchor_x = CONTROLLER_LEFT + rect_x + rect_w / 2.0;
            let anchor_y = CONTROLLER_TOP + rect_y + rect_h / 2.0;
            let y = top + index as f32 * step;
            let dy = y - anchor_y;
            let slope = if left {
                if dy < 0.0 {
                    LEADER_SLOPE_K
                } else {
                    -LEADER_SLOPE_K
                }
            } else if dy < 0.0 {
                -LEADER_SLOPE_K
            } else {
                LEADER_SLOPE_K
            };
            let elbow_x = anchor_x + dy / slope;
            labels.push(LabelPlacement { control, left, y });
            segments.push(LeaderSegment {
                control, points: [[anchor_x, anchor_y], [elbow_x, y]], });
            segments.push(LeaderSegment {
                control, points: [[elbow_x, y], [label_edge_x, y]], });
        }
    }
    (labels, segments)
}
fn overlay_columns(swap_ab: bool) -> (Vec<Control>, Vec<Control>) {
    let (labels, _) = overlay_layout(swap_ab);
    let mut lefts = Vec::new();
    let mut rights = Vec::new();
    for label in labels {
        if label.left {
            lefts.push(label.control);
        } else {
            rights.push(label.control);
        }
    }
    (lefts, rights)
}
fn display_path() -> String {
    let Some(path) = gamepad::config_path() else {
        return "no config directory".into();
    };
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}
fn next_layer(layer: LayerId) -> LayerId {
    let index = LayerId::ALL.iter().position(|entry| *entry == layer).unwrap_or(0);
    LayerId::ALL[(index + 1) % LayerId::ALL.len()]
}
fn previous_layer(layer: LayerId) -> LayerId {
    let index = LayerId::ALL.iter().position(|entry| *entry == layer).unwrap_or(0);
    LayerId::ALL[(index + LayerId::ALL.len() - 1) % LayerId::ALL.len()]
}
fn focus_island(focus: GamepadFocus) -> usize {
    match focus {
        GamepadFocus::Layer => 0, GamepadFocus::Control(_) => 1, GamepadFocus::SwapAb
        | GamepadFocus::ModeChord
        | GamepadFocus::ControlCenterChord
        | GamepadFocus::Deadzone => 2, GamepadFocus::Override(_) | GamepadFocus::OverrideAdd => 3, GamepadFocus::Reset | GamepadFocus::Import | GamepadFocus::Export => 4, }
}
fn adjust_deadzone(deadzone: f32, increase: bool) -> f32 {
    let step = if increase {
        DEADZONE_STEP
    } else {
        -DEADZONE_STEP
    };
    ((deadzone + step).clamp(0.0, 0.99) * 100.0).round() / 100.0
}
fn focus_neighbor_with_overrides( focus: GamepadFocus, dir: NavDir, swap_ab: bool, selected: Control, override_count: usize, ) -> GamepadFocus {
    match focus {
        GamepadFocus::Layer => match dir {
            NavDir::Down => GamepadFocus::Control(selected), _ => GamepadFocus::Layer, }, GamepadFocus::Control(control) => {
            let (lefts, rights) = overlay_columns(swap_ab);
            let (on_left, index, column) =
                if let Some(index) = lefts.iter().position(|entry| *entry == control) {
                    (true, index, &lefts)
                } else if let Some(index) = rights.iter().position(|entry| *entry == control) {
                    (false, index, &rights)
                } else {
                    return match dir {
                        NavDir::Up => GamepadFocus::Layer, NavDir::Down => GamepadFocus::SwapAb, _ => GamepadFocus::Control(control), };
                };
            match dir {
                NavDir::Up if index > 0 => GamepadFocus::Control(column[index - 1]), NavDir::Up => GamepadFocus::Layer, NavDir::Down if index + 1 < column.len() => {
                    GamepadFocus::Control(column[index + 1])
                }
                NavDir::Down => GamepadFocus::SwapAb, NavDir::Left if !on_left => {
                    GamepadFocus::Control(lefts[index.min(lefts.len().saturating_sub(1))])
                }
                NavDir::Right if on_left => {
                    GamepadFocus::Control(rights[index.min(rights.len().saturating_sub(1))])
                }
                _ => GamepadFocus::Control(control), }
        }
        GamepadFocus::SwapAb => match dir {
            NavDir::Up => GamepadFocus::Control(selected), NavDir::Down => GamepadFocus::ModeChord, _ => GamepadFocus::SwapAb, }, GamepadFocus::ModeChord => match dir {
            NavDir::Up => GamepadFocus::SwapAb, NavDir::Down => GamepadFocus::ControlCenterChord, _ => GamepadFocus::ModeChord, }, GamepadFocus::ControlCenterChord => match dir {
            NavDir::Up => GamepadFocus::ModeChord, NavDir::Down => GamepadFocus::Deadzone, _ => GamepadFocus::ControlCenterChord, }, GamepadFocus::Deadzone => match dir {
            NavDir::Up => GamepadFocus::ControlCenterChord, NavDir::Down => {
                if override_count > 0 {
                    GamepadFocus::Override(0)
                } else {
                    GamepadFocus::OverrideAdd
                }
            }
            _ => GamepadFocus::Deadzone, }, GamepadFocus::Override(index) => match dir {
            NavDir::Up => {
                if index == 0 {
                    GamepadFocus::Deadzone
                } else {
                    GamepadFocus::Override(index - 1)
                }
            }
            NavDir::Down => {
                if index + 1 < override_count {
                    GamepadFocus::Override(index + 1)
                } else {
                    GamepadFocus::OverrideAdd
                }
            }
            _ => GamepadFocus::Override(index), }, GamepadFocus::OverrideAdd => match dir {
            NavDir::Up => {
                if override_count > 0 {
                    GamepadFocus::Override(override_count - 1)
                } else {
                    GamepadFocus::Deadzone
                }
            }
            NavDir::Down => GamepadFocus::Reset, _ => GamepadFocus::OverrideAdd, }, GamepadFocus::Reset => match dir {
            NavDir::Up => {
                if override_count > 0 {
                    GamepadFocus::Override(override_count - 1)
                } else {
                    GamepadFocus::OverrideAdd
                }
            }
            NavDir::Right => GamepadFocus::Import, _ => GamepadFocus::Reset, }, GamepadFocus::Import => match dir {
            NavDir::Up => GamepadFocus::OverrideAdd, NavDir::Left => GamepadFocus::Reset, NavDir::Right => GamepadFocus::Export, _ => GamepadFocus::Import, }, GamepadFocus::Export => match dir {
            NavDir::Up => GamepadFocus::OverrideAdd, NavDir::Left => GamepadFocus::Import, _ => GamepadFocus::Export, }, }
}
fn action_menu( layer: LayerId, control: Control, current: &Action, ) -> Vec<(SharedString, MenuChoice)> {
    let long_ms = match current {
        Action::HomeRecents { long_ms } => *long_ms, _ => gamepad::HOME_LONG_MS, };
    let mut entries: Vec<(SharedString, MenuChoice)> = Vec::new();
    if control.is_right_stick() {
        entries.push(("Pointer".into(), MenuChoice::Set(Action::Pointer)));
    }
    entries.extend([ ("Unassigned".into(), MenuChoice::Set(Action::None)), ("App drawer".into(), MenuChoice::Set(Action::AppDrawer)), ( "Control center".into(), MenuChoice::Set(Action::ControlCenter), ),
        ("Home (Super)".into(), MenuChoice::Set(Action::Home)), ( "Recents (Super + A)".into(), MenuChoice::Set(Action::Recents), ), ( "Home; hold for Recents".into(), MenuChoice::Set(Action::HomeRecents { long_ms }), ),
        ("Hold a key…".into(), MenuChoice::Key(KeyBehavior::Hold)), ("Tap a key once…".into(), MenuChoice::Key(KeyBehavior::Tap)), ( "Toggle a key on/off…".into(), MenuChoice::Key(KeyBehavior::Latch), ),
        ("Hold a key chord…".into(), MenuChoice::Chord), ]);
    for button in MouseButton::ALL {
        entries.push(( button.label().into(), MenuChoice::Set(Action::MouseButton { button }), ));
    }
    for (label, axis, direction) in [ ("Scroll up", ScrollAxis::Vertical, 1), ("Scroll down", ScrollAxis::Vertical, -1), ("Scroll left", ScrollAxis::Horizontal, -1), ("Scroll right", ScrollAxis::Horizontal, 1), ] {
        entries.push(( label.into(), MenuChoice::Set(Action::Scroll { axis, direction }), ));
    }
    entries.push(( "Slow pointer while held".into(), MenuChoice::Set(Action::SlowPointer), ));
    if layer == LayerId::Base {
        entries.push(( "Hold for overlay layer".into(), MenuChoice::Set(Action::HoldLayer {
                layer: LayerId::Overlay, }), ));
    }
    entries.push(( "Toggle on-screen keyboard".into(), MenuChoice::Set(Action::OskToggle), ));
    for input in OskVerb::ALL {
        entries.push(( format!("OSK · {}", input.label()).into(), MenuChoice::Set(Action::OskInput {
                input, fallback: None, }), ));
    }
    entries.push(( "OSK · Previous candidate, else Shift".into(), MenuChoice::Set(Action::OskInput {
            input: OskVerb::CandidatePrev, fallback: Some(OskVerb::Shift), }), ));
    entries.push(( "OSK · Next candidate, else Space".into(), MenuChoice::Set(Action::OskInput {
            input: OskVerb::CandidateNext, fallback: Some(OskVerb::Space), }), ));
    for input in NavVerb::ALL {
        entries.push(( format!("Navigation · {}", input.label()).into(), MenuChoice::Set(Action::NavInput { input }), ));
    }
    for input in FocusVerb::ALL {
        entries.push(( format!("Focus · {}", input.label()).into(), MenuChoice::Set(Action::Focus { input }), ));
    }
    entries
}
impl Settings {
    pub(super) fn follow_gamepad(&mut self, cx: &mut Context<Self>) {
        if !self.screen.is_page("gamepad") {
            if self.gamepad.dirty {
                self.gamepad.save_seq = self.gamepad.save_seq.wrapping_add(1);
                self.gamepad.save_task = None;
                self.write_gamepad(cx);
            }
            if !self.gamepad.dirty {
                self.gamepad.loaded = false;
            }
            return;
        }
        if self.gamepad.loaded {
            if self.gamepad.dirty && self.gamepad.save_task.is_none() {
                self.schedule_gamepad_save(cx);
            }
            return;
        }
        self.gamepad.loaded = true;
        self.gamepad.generation = self.gamepad.generation.wrapping_add(1);
        let (config, stored, error, load_failed) =
            match gamepad::config_path().map(|path| gamepad::load_file(&path)) {
                Some(Load::Found(config)) => (config, true, None, false), Some(Load::Missing) | None => (GamepadConfig::default(), false, None, false),
                Some(Load::Invalid(error)) => (GamepadConfig::default(), false, Some(error), true), };
        self.gamepad.config = config;
        self.gamepad.stored = stored;
        self.gamepad.dirty = false;
        self.gamepad.load_failed = load_failed;
        self.gamepad.error = error;
        self.gamepad.layer = LayerId::Base;
        self.gamepad.selected = Control::A;
        self.gamepad.focus = GamepadFocus::Control(Control::A);
        self.gamepad.focus_island = 1;
    }
    pub(super) fn gamepad_page(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        let live = layer.live();
        vec![ self.gamepad_layer_island(live, cx), self.gamepad_controller_island(live, cx), self.gamepad_options_island(live, cx), self.gamepad_overrides_island(live, cx), self.gamepad_file_island(live, cx), ]
    }
    pub(super) fn gamepad_key( &mut self, key: &str, window: &mut Window, cx: &mut Context<Self>, ) -> bool {
        if key == "enter" || key == "return" {
            self.gamepad_activate(window, cx);
            return true;
        }
        let dir = match key {
            "up" => NavDir::Up, "down" => NavDir::Down, "left" => NavDir::Left, "right" => NavDir::Right, _ => return false, };
        match (self.gamepad.focus, dir) {
            (GamepadFocus::Layer, NavDir::Left) => {
                self.gamepad.layer = previous_layer(self.gamepad.layer);
                cx.notify();
            }
            (GamepadFocus::Layer, NavDir::Right) => {
                self.gamepad.layer = next_layer(self.gamepad.layer);
                cx.notify();
            }
            (GamepadFocus::Deadzone, NavDir::Left) | (GamepadFocus::Deadzone, NavDir::Right) => {
                let value = adjust_deadzone(self.gamepad.config.deadzone, dir == NavDir::Right);
                if (self.gamepad.config.deadzone - value).abs() > 1e-6 {
                    self.gamepad.config.deadzone = value;
                    self.mark_gamepad_dirty(cx);
                }
            }
            _ => {
                let next = focus_neighbor_with_overrides( self.gamepad.focus, dir, self.gamepad.config.swap_ab, self.gamepad.selected, self.gamepad.config.app_overrides.len(), );
                if next != self.gamepad.focus {
                    self.gamepad.focus = next;
                    if let GamepadFocus::Control(control) = next {
                        self.gamepad.selected = control;
                    }
                    self.reveal_gamepad_focus();
                    cx.notify();
                }
            }
        }
        true
    }
    fn gamepad_activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.gamepad.focus {
            GamepadFocus::Layer => {
                self.gamepad.layer = next_layer(self.gamepad.layer);
                cx.notify();
            }
            GamepadFocus::Control(control) => {
                self.gamepad.selected = control;
                self.choose_gamepad_action(cx);
            }
            GamepadFocus::SwapAb => {
                self.gamepad.config.swap_ab = !self.gamepad.config.swap_ab;
                self.mark_gamepad_dirty(cx);
            }
            GamepadFocus::ModeChord => self.choose_gamepad_chord_first(ChordKind::Mode, cx), GamepadFocus::ControlCenterChord => {
                self.choose_gamepad_chord_first(ChordKind::ControlCenter, cx)
            }
            GamepadFocus::Deadzone => {}
            GamepadFocus::Override(index) => {
                if let Some(app_id) = self.gamepad.config.app_overrides.keys().nth(index).cloned() {
                    self.gamepad_override_mode_dialog(app_id, true, cx);
                }
            }
            GamepadFocus::OverrideAdd => self.add_gamepad_override(window, cx), GamepadFocus::Reset => self.confirm_gamepad_reset(cx), GamepadFocus::Import => self.import_gamepad(cx),
            GamepadFocus::Export => self.export_gamepad(cx), }
    }
    fn reveal_gamepad_focus(&mut self) {
        let island = focus_island(self.gamepad.focus);
        let island_changed = island != self.gamepad.focus_island;
        if island_changed {
            self.gamepad.focus_island = island;
        }
        let bounds = self.gamepad.focus_bounds.borrow().get(&self.gamepad.focus).copied();
        if let Some(bounds) = bounds {
            let screen = self.screen.clone();
            let scroll = self.scroll(&screen);
            if let Some(target) = super::reveal_scroll(&scroll, bounds, 14.0) {
                let offset = f32::from(scroll.offset().y);
                scroll.set_offset(gpui::point(px(0.), px(target)));
                super::shift_bounds(&self.gamepad.focus_bounds, target - offset);
            }
        } else if island_changed {
            let screen = self.screen.clone();
            let scroll = self.scroll(&screen);
            let offset = f32::from(scroll.offset().y);
            scroll.set_offset(gpui::point(px(0.), px(0.)));
            super::shift_bounds(&self.gamepad.focus_bounds, -offset);
        }
    }
    fn schedule_gamepad_save(&mut self, cx: &mut Context<Self>) {
        self.gamepad.save_seq = self.gamepad.save_seq.wrapping_add(1);
        let seq = self.gamepad.save_seq;
        self.gamepad.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            let _ = this.update(cx, |view, cx| view.flush_gamepad_save(seq, cx));
        }));
    }
    fn mark_gamepad_dirty(&mut self, cx: &mut Context<Self>) {
        self.gamepad.dirty = true;
        self.gamepad.error = None;
        self.schedule_gamepad_save(cx);
        cx.notify();
    }
    fn flush_gamepad_save(&mut self, seq: u64, cx: &mut Context<Self>) {
        if seq != self.gamepad.save_seq {
            return;
        }
        self.gamepad.save_task = None;
        self.write_gamepad(cx);
    }
    fn write_gamepad(&mut self, cx: &mut Context<Self>) {
        let Some(path) = gamepad::config_path() else {
            self.gamepad.error = Some("No config directory (HOME is not set)".to_owned());
            cx.notify();
            return;
        };
        match persist_gamepad(&self.gamepad.config, &path, self.gamepad.load_failed) {
            Ok(()) => {
                self.gamepad.dirty = false;
                self.gamepad.stored = true;
                self.gamepad.load_failed = false;
                self.gamepad.error = None;
            }
            Err(error) => self.gamepad.error = Some(error), }
        cx.notify();
    }
    fn gamepad_layer_island(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let picked = LayerId::ALL.iter().position(|layer| *layer == self.gamepad.layer).unwrap_or(0);
        let options: &'static [&'static str] = &["Normal", "Overlay", "OSK", "Nav"];
        let segmented = self.segmented( options, picked, live, cx, Rc::new(|this, ix, _, cx| {
                    if let Some(&layer) = LayerId::ALL.get(ix) {
                        this.gamepad.layer = layer;
                        this.gamepad.focus = GamepadFocus::Layer;
                        this.reveal_gamepad_focus();
                        cx.notify();
                    }
                }), ).when(self.gamepad.focus == GamepadFocus::Layer, |segmented| {
                segmented.shadow(self.focus_ring())
            });
        let focus_bounds = self.gamepad.focus_bounds.clone();
        let layer_control = div().px(px(12.)).on_children_prepainted(move |bounds, _, _| {
                if let Some(bound) = bounds.first() {
                    focus_bounds.borrow_mut().insert(GamepadFocus::Layer, *bound);
                }
            }).child(segmented);
        island(&self.look).child(self.caption("Layer").px(px(16.)).pt(px(12.)).pb(px(8.))).child(layer_control).child(
                div().px(px(16.)).pt(px(10.)).pb(px(14.)).text_size(px(13.)).text_color(solid(self.look.palette.secondary)).child(say(self.gamepad.layer.detail())), )
    }
    fn gamepad_controller_island(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let foreground = self.look.palette.foreground;
        let secondary = self.look.palette.secondary;
        let swap_ab = self.gamepad.config.swap_ab;
        let focus_bounds = self.gamepad.focus_bounds.clone();
        let mut targets: Vec<Option<GamepadFocus>> = vec![None];
        for &(base, ..) in HOTSPOTS.iter() {
            targets.push(Some(GamepadFocus::Control(physical_control(base, swap_ab))));
        }
        let mut controller_canvas = div().relative().w(px(CANVAS_WIDTH)).h(px(CANVAS_HEIGHT)).on_children_prepainted(move |bounds, _, _| {
                let mut store = focus_bounds.borrow_mut();
                for (target, bound) in targets.iter().zip(bounds.iter()) {
                    if let Some(focus) = target {
                        store.insert(*focus, *bound);
                    }
                }
            }).child( img((*CONTROLLER_IMAGE).clone()).absolute().left(px(0.)).top(px(0.)).w(px(CANVAS_WIDTH)).h(px(CANVAS_HEIGHT)).object_fit(gpui::ObjectFit::Fill), );
        for &(base, x, y, w, h) in HOTSPOTS.iter() {
            let control = physical_control(base, swap_ab);
            controller_canvas =
                controller_canvas.child(self.gamepad_slot(control, x, y, w, h, live, cx));
        }
        let (placements, segments) = overlay_layout(swap_ab);
        let label_targets: Vec<GamepadFocus> = placements.iter().map(|placement| GamepadFocus::Control(placement.control)).collect();
        let label_focus_bounds = self.gamepad.focus_bounds.clone();
        let layer = self.gamepad.layer;
        let selected_control = self.gamepad.selected;
        let focus = self.gamepad.focus;
        let is_highlighted =
            |control: Control| is_highlighted_control(control, selected_control, focus);
        let (active_segments, normal_segments): (Vec<LeaderSegment>, Vec<LeaderSegment>) = segments.into_iter().partition(|segment| is_highlighted(segment.control));
        let line_color = color(secondary, 0.55);
        let accent_color = solid(self.look.accent);
        let leaders = canvas( |_, _, _| (), move |bounds, (), window, _| {
                let origin = bounds.origin;
                for (segment, width, color) in normal_segments.iter().map(|segment| (segment, 1.2f32, line_color)).chain( active_segments.iter().map(|segment| (segment, 2.4f32, accent_color)), )
                {
                    let mut builder = PathBuilder::stroke(px(width));
                    builder.move_to(point( origin.x + px(segment.points[0][0]), origin.y + px(segment.points[0][1]), ));
                    builder.line_to(point( origin.x + px(segment.points[1][0]), origin.y + px(segment.points[1][1]), ));
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, color);
                    }
                }
            }, ).absolute().left(px(0.)).top(px(0.)).w(px(COMPOSITE_WIDTH)).h(px(COMPOSITE_HEIGHT));
        let accent = self.look.accent;
        let mut labels = Vec::new();
        for placement in placements {
            let highlighted = is_highlighted(placement.control);
            let action = self.gamepad.config.action(layer, placement.control);
            let ink = if highlighted { accent } else { secondary };
            let binding_weight = if highlighted {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            };
            let x = if placement.left {
                0.0
            } else {
                CONTROLLER_LEFT + CANVAS_WIDTH + LEADER_GUTTER
            };
            labels.push( div().absolute().left(px(x)).top(px(placement.y - LABEL_HEIGHT / 2.0)).w(px(LABEL_COLUMN_WIDTH)).h(px(LABEL_HEIGHT)).px(px(6.)).flex().flex_col().justify_center().when(highlighted, |label| {
                        label.bg(color(accent, 0.12)).rounded(px(6.))
                    }).child( div().w_full().min_w_0().truncate().text_size(px(10.5)).font_weight(FontWeight::BOLD).text_color(solid(accent)).child(say(overlay_control_label(placement.control))), ).child(
                        div().w_full().min_w_0().truncate().text_size(px(11.5)).font_weight(binding_weight).text_color(solid(ink)).child(say(action.summary())), ), );
        }
        let canvas_div = div().relative().w(px(COMPOSITE_WIDTH)).h(px(COMPOSITE_HEIGHT)).on_children_prepainted(move |bounds, _, _| {
                let mut store = label_focus_bounds.borrow_mut();
                for (index, target) in label_targets.iter().enumerate() {
                    if let Some(bound) = bounds.get(index + 2) {
                        store.insert(*target, *bound);
                    }
                }
            }).child( div().absolute().left(px(CONTROLLER_LEFT)).top(px(CONTROLLER_TOP)).w(px(CANVAS_WIDTH)).h(px(CANVAS_HEIGHT)).child(controller_canvas), ).child(leaders).children(labels);
        let selected = self.gamepad.selected;
        let action = self.gamepad.config.action(self.gamepad.layer, selected);
        let unbound = *action == Action::None;
        let detail: SharedString = format!( "{} · {}", self.gamepad.layer.label(), selected.physical(swap_ab)
        ).into();
        let card = div().id("gamepad-selected-control").role(gpui::Role::Button).aria_label(selected.label()).px(px(14.)).py(px(10.)).rounded(px(12.)).bg(color(foreground, 0.05)).border(px(1.))
            .border_color(color(foreground, 0.08)).flex().flex_col().gap(px(2.)).child(self.text_column(selected.label(), Some(detail))).child(
                div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(solid(if unbound {
                        self.look.palette.secondary
                    } else {
                        self.look.accent_text
                    })).child(say(action.summary())), );
        let card = self.live(card, live, cx, move |this, _, cx| {
            this.gamepad.selected = selected;
            this.gamepad.focus = GamepadFocus::Control(selected);
            this.choose_gamepad_action(cx);
        });
        island(&self.look).child( self.caption(format!("Controller · {} layer", self.gamepad.layer.label())).px(px(16.)).pt(px(12.)).pb(px(4.)), ).child(div().py(px(4.)).flex().justify_center().child(canvas_div)).child(
                div().px(px(16.)).pb(px(8.)).text_size(px(12.)).text_color(solid(self.look.palette.secondary)).child(say("Select a control to set what it does in this layer.")),
            ).child(self.separator(0.)).child(self.caption("Selected control").px(px(16.)).pt(px(10.))).child(div().px(px(16.)).pt(px(6.)).pb(px(12.)).child(card))
    }
    fn gamepad_slot( &self, control: Control, left: f32, top: f32, width: f32, height: f32, live: bool, cx: &mut Context<Self>, ) -> Stateful<Div> {
        let focused = self.gamepad.focus == GamepadFocus::Control(control);
        let selected = self.gamepad.selected == control;
        let accent = self.look.accent;
        let slot = div().id(SharedString::from(format!("gamepad-pad-{}", control.key()))).role(gpui::Role::Button).aria_label(control.label()).absolute().left(px(left)).top(px(top)).w(px(width)).h(px(height)).rounded(px(6.));
        let slot = if focused {
            slot.bg(color(accent, 0.20)).border(px(2.)).border_color(solid(accent)).shadow(self.focus_ring())
        } else if selected {
            slot.bg(color(accent, 0.10)).border(px(1.)).border_color(color(accent, 0.75))
        } else {
            slot
        };
        if !live {
            return slot;
        }
        slot.cursor_pointer().active(|style| style.opacity(0.85)).on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                cx.stop_propagation();
                if this.dialog.is_open() {
                    this.dismiss(window, cx);
                    return;
                }
                this.gamepad.selected = control;
                this.gamepad.focus = GamepadFocus::Control(control);
                this.choose_gamepad_action(cx);
            }))
    }
    fn gamepad_options_island(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let focus = self.gamepad.focus;
        let swap_ab = self.gamepad.config.swap_ab;
        let swap_row = self.row( "gamepad-swap-ab", Some(Icon::Flip), "Swap A/B (Nintendo layout)", Some( "Off: bottom is A, right is B (Xbox). On: bottom is B, right is A (Nintendo-style).".into(), ), (true, false),
            ).child(self.toggle(swap_ab)).when(focus == GamepadFocus::SwapAb, |row| {
                row.bg(color(self.look.accent, 0.12)).shadow(self.focus_ring())
            });
        let swap_row = self.live(swap_row, live, cx, move |this, _, cx| {
            this.gamepad.focus = GamepadFocus::SwapAb;
            this.gamepad.config.swap_ab = !this.gamepad.config.swap_ab;
            this.mark_gamepad_dirty(cx);
        });
        let chord = chord_label(&self.gamepad.config.mode_chord);
        let chord_row = self.row( "gamepad-mode-chord", Some(Icon::Gamepad), "Mode switch chord", Some( "Press both together to switch between mouse/keyboard mode and gamepad passthrough.".into(), ), (false, false),
            ).child(self.value(chord)).child(self.chevron()).when(focus == GamepadFocus::ModeChord, |row| {
                row.bg(color(self.look.accent, 0.12)).shadow(self.focus_ring())
            });
        let chord_row = self.live(chord_row, live, cx, |this, _, cx| {
            this.gamepad.focus = GamepadFocus::ModeChord;
            this.choose_gamepad_chord_first(ChordKind::Mode, cx);
        });
        let control_center_chord = chord_label(&self.gamepad.config.control_center_chord);
        let control_center_row = self.row( "gamepad-control-center-chord", Some(Icon::Gamepad), "Control Center chord", Some("Press both together to open Denial's Control Center.".into()), (false, false),
            ).child(self.value(control_center_chord)).child(self.chevron()).when(focus == GamepadFocus::ControlCenterChord, |row| {
                row.bg(color(self.look.accent, 0.12)).shadow(self.focus_ring())
            });
        let control_center_row = self.live(control_center_row, live, cx, |this, _, cx| {
            this.gamepad.focus = GamepadFocus::ControlCenterChord;
            this.choose_gamepad_chord_first(ChordKind::ControlCenter, cx);
        });
        let deadzone = self.gamepad.config.deadzone.clamp(0.0, 0.99);
        let percent = (deadzone * 100.0).round() as i32;
        let deadzone_row = self.slider_row( "gamepad-deadzone", Some(Icon::Mouse), "Pointer deadzone", Some( "Right stick deadzone in mouse/keyboard mode, as a share of full deflection (0–99%).".into(), ),
                format!("{percent}%").into(), deadzone, live, (false, true), cx, Rc::new(|this, level, _done, cx| {
                    let value = ((level.clamp(0.0, 1.0) * 100.0).round() / 100.0).min(0.99);
                    this.gamepad.focus = GamepadFocus::Deadzone;
                    if (this.gamepad.config.deadzone - value).abs() > 1e-6 {
                        this.gamepad.config.deadzone = value;
                        this.mark_gamepad_dirty(cx);
                    } else {
                        cx.notify();
                    }
                }), ).when(focus == GamepadFocus::Deadzone, |row| {
                row.bg(color(self.look.accent, 0.12)).shadow(self.focus_ring())
            });
        let focus_bounds = self.gamepad.focus_bounds.clone();
        island(&self.look).on_children_prepainted(move |bounds, _, _| {
                let mut store = focus_bounds.borrow_mut();
                for (ix, focus) in [ (0usize, GamepadFocus::SwapAb), (2, GamepadFocus::ModeChord), (4, GamepadFocus::ControlCenterChord), (6, GamepadFocus::Deadzone), ] {
                    if let Some(bound) = bounds.get(ix) {
                        store.insert(focus, *bound);
                    }
                }
            }).child(swap_row).child(self.separator(0.)).child(chord_row).child(self.separator(0.)).child(control_center_row).child(self.separator(0.)).child(deadzone_row)
    }
    fn gamepad_overrides_island(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let focus = self.gamepad.focus;
        let entries: Vec<(String, gamepad::AppOverrideMode)> = self.gamepad.config.app_overrides.iter().map(|(app_id, mode)| (app_id.clone(), *mode)).collect();
        let mut targets: Vec<Option<GamepadFocus>> = vec![None, None];
        let mut island_div = island(&self.look).child( self.caption("Per-app overrides").px(px(16.)).pt(px(12.)).pb(px(8.)), ).child(
                div().px(px(16.)).pb(px(10.)).text_size(px(13.)).text_color(solid(self.look.palette.secondary)).child(say( "Apps listed here use a fixed mode; apps not listed follow Auto.", )), );
        if !entries.is_empty() {
            for (ix, (app_id, mode)) in entries.iter().enumerate() {
                if ix > 0 {
                    island_div = island_div.child(self.separator(0.));
                    targets.push(None);
                }
                let row = self.row( SharedString::from(format!("gamepad-override-{ix}")), None, app_id.to_owned(), Some(gamepad::AppOverrideMode::label(*mode).into()), (ix == 0, false),
                    ).child(self.chevron()).when(focus == GamepadFocus::Override(ix), |row| {
                        row.bg(color(self.look.accent, 0.12)).shadow(self.focus_ring())
                    });
                let app_id_click = app_id.to_owned();
                let row = self.live(row, live, cx, move |this, _, cx| {
                    this.gamepad.focus = GamepadFocus::Override(ix);
                    this.gamepad_override_mode_dialog(app_id_click.clone(), true, cx);
                });
                island_div = island_div.child(row);
                targets.push(Some(GamepadFocus::Override(ix)));
            }
            island_div = island_div.child(self.separator(0.));
            targets.push(None);
        }
        let add_row = self.row( "gamepad-override-add", Some(Icon::Plus), "Add app override", Some("Enter an application ID and choose mk or passthrough.".into()), (entries.is_empty(), true),
            ).child(self.chevron()).when(focus == GamepadFocus::OverrideAdd, |row| {
                row.bg(color(self.look.accent, 0.12)).shadow(self.focus_ring())
            });
        let add_row = self.live(add_row, live, cx, |this, window, cx| {
            this.gamepad.focus = GamepadFocus::OverrideAdd;
            this.add_gamepad_override(window, cx);
        });
        island_div = island_div.child(add_row);
        targets.push(Some(GamepadFocus::OverrideAdd));
        let focus_bounds = self.gamepad.focus_bounds.clone();
        island_div.on_children_prepainted(move |bounds, _, _| {
            let mut store = focus_bounds.borrow_mut();
            for (target, bound) in targets.iter().zip(bounds.iter()) {
                if let Some(target) = target {
                    store.insert(*target, *bound);
                }
            }
        })
    }
    fn gamepad_file_island(&self, live: bool, cx: &mut Context<Self>) -> Div {
        let focus = self.gamepad.focus;
        let status: Div = if let Some(error) = &self.gamepad.error {
            div().text_color(solid(self.look.palette.error)).child(say(error.clone()))
        } else if self.gamepad.load_failed {
            div().text_color(solid(self.look.palette.error)).child(say( "The layout file could not be read; editing keeps it as gamepad.json.invalid and saves a new one.", ))
        } else if self.gamepad.dirty {
            div().text_color(solid(self.look.palette.secondary)).child(say("Saving changes…"))
        } else if self.gamepad.stored {
            div().text_color(solid(self.look.palette.secondary)).child(say(format!("Saved to {}", display_path())))
        } else {
            div().text_color(solid(self.look.palette.secondary)).child(say(format!( "Built-in defaults · changes save automatically to {}", display_path()
                )))
        };
        let reset = self.button( "gamepad-reset", "Reset", Fill::Control, live, cx, |this, _, cx| {
                    this.gamepad.focus = GamepadFocus::Reset;
                    this.confirm_gamepad_reset(cx);
                }, ).when(focus == GamepadFocus::Reset, |button| {
                button.shadow(self.focus_ring())
            });
        let import = self.button( "gamepad-import", "Import", Fill::Control, live, cx, |this, _, cx| {
                    this.gamepad.focus = GamepadFocus::Import;
                    this.import_gamepad(cx);
                }, ).when(focus == GamepadFocus::Import, |button| {
                button.shadow(self.focus_ring())
            });
        let export = self.button( "gamepad-export", "Export", Fill::Control, live, cx, |this, _, cx| {
                    this.gamepad.focus = GamepadFocus::Export;
                    this.export_gamepad(cx);
                }, ).when(focus == GamepadFocus::Export, |button| {
                button.shadow(self.focus_ring())
            });
        let focus_bounds = self.gamepad.focus_bounds.clone();
        let button_row = self.buttons([reset, import, export]).on_children_prepainted(move |bounds, _, _| {
                let mut store = focus_bounds.borrow_mut();
                for (focus, bound) in [ GamepadFocus::Reset, GamepadFocus::Import, GamepadFocus::Export, ].iter().zip(bounds.iter())
                {
                    store.insert(*focus, *bound);
                }
            });
        island(&self.look).child( self.caption("Layout file").px(px(16.)).pt(px(12.)).pb(px(10.)), ).child(
                div().px(px(16.)).pb(px(14.)).flex().flex_col().gap(px(10.)).child(button_row).child(div().text_size(px(13.)).child(status)), )
    }
    fn choose_gamepad_action(&mut self, cx: &mut Context<Self>) {
        let layer = self.gamepad.layer;
        let control = self.gamepad.selected;
        let current = self.gamepad.config.action(layer, control).clone();
        let entries = action_menu(layer, control, &current);
        let picked = entries.iter().position(|(_, choice)| matches!(choice, MenuChoice::Set(action) if action == &current)).or_else(|| match &current {
                Action::Key { behavior, .. } => entries.iter().position( |(_, choice)| matches!(choice, MenuChoice::Key(entry) if entry == behavior), ),
                Action::Chord { .. } => entries.iter().position(|(_, choice)| matches!(choice, MenuChoice::Chord)), Action::OskInput { input, fallback } => entries.iter().position(|(_, choice)| {
                    matches!( choice, MenuChoice::Set(Action::OskInput {
                            input: entry, fallback: entry_fallback, }) if entry == input && entry_fallback == fallback
                    )
                }), _ => None, }).unwrap_or(entries.len());
        let options: Vec<SharedString> = entries.iter().map(|(label, _)| label.clone()).collect();
        let actions: Vec<MenuChoice> = entries.into_iter().map(|(_, choice)| choice).collect();
        self.show( Dialog::Pick {
                title: format!("{} · {} layer", control.label(), layer.label()).into(), options, picked, pick: Rc::new(move |this, ix, window, cx| {
                    let Some(choice) = actions.get(ix) else {
                        return;
                    };
                    match choice {
                        MenuChoice::Set(action) => {
                            this.set_gamepad_action(layer, control, action.clone(), cx);
                        }
                        MenuChoice::Key(behavior) => {
                            this.choose_gamepad_key(control, layer, *behavior, cx);
                        }
                        MenuChoice::Chord => {
                            this.gamepad_chord_dialog(control, layer, window, cx);
                        }
                    }
                }), }, cx, );
    }
    fn set_gamepad_action( &mut self, layer: LayerId, control: Control, action: Action, cx: &mut Context<Self>, ) {
        self.gamepad.config.set_action(layer, control, action);
        self.gamepad.selected = control;
        self.gamepad.focus = GamepadFocus::Control(control);
        self.reveal_gamepad_focus();
        self.mark_gamepad_dirty(cx);
    }
    fn choose_gamepad_key( &mut self, control: Control, layer: LayerId, behavior: KeyBehavior, cx: &mut Context<Self>, ) {
        let current_key = match self.gamepad.config.action(layer, control) {
            Action::Key { key, .. } => gamepad::keys().position(|entry| entry.name == key), _ => None, };
        let custom = gamepad::key_count();
        let mut options: Vec<SharedString> =
            gamepad::keys().map(|entry| entry.label.into()).collect();
        options.push("Custom key…".into());
        let picked = current_key.unwrap_or(options.len());
        self.show( Dialog::Pick {
                title: format!("{} · {}", control.label(), key_behavior_title(behavior)).into(), options, picked, pick: Rc::new(move |this, ix, window, cx| {
                    if ix == custom {
                        this.gamepad_custom_key_dialog(control, layer, behavior, window, cx);
                    } else if let Some(entry) = gamepad::key_at(ix) {
                        this.set_gamepad_action( layer, control, Action::Key {
                                key: entry.name.to_owned(), behavior, }, cx, );
                    }
                }), }, cx, );
    }
    fn gamepad_custom_key_dialog( &mut self, control: Control, layer: LayerId, behavior: KeyBehavior, window: &mut Window, cx: &mut Context<Self>, ) {
        let initial = match self.gamepad.config.action(layer, control) {
            Action::Key {
                key, behavior: current, } if *current == behavior => key.clone(), _ => String::new(), };
        self.output_field.update(cx, |field, cx| field.set_text(initial, cx));
        self.show( Dialog::TextEdit {
                title: "Custom key".into(), detail: "Enter a key name from the built-in list, such as KEY_PAUSE or KEY_K.", valid: Rc::new(|text| gamepad::parse_custom_key(text).is_some()),
                save: Rc::new(move |this, text, cx| {
                    if let Some(key) = gamepad::parse_custom_key(&text) {
                        this.set_gamepad_action(layer, control, Action::Key { key, behavior }, cx);
                    }
                }), }, cx, );
        window.focus(&self.output_field.focus_handle(cx), cx);
    }
    fn gamepad_chord_dialog( &mut self, control: Control, layer: LayerId, window: &mut Window, cx: &mut Context<Self>, ) {
        let initial = match self.gamepad.config.action(layer, control) {
            Action::Chord { keys } => keys.join("+"), _ => String::new(), };
        self.output_field.update(cx, |field, cx| field.set_text(initial, cx));
        self.show( Dialog::TextEdit {
                title: "Key chord".into(), detail: "Hold these keys together. Join evdev names with +, such as KEY_LEFTALT+KEY_ENTER.", valid: Rc::new(|text| gamepad::parse_custom_chord(text).is_some()),
                save: Rc::new(move |this, text, cx| {
                    if let Some(keys) = gamepad::parse_custom_chord(&text) {
                        this.set_gamepad_action(layer, control, Action::Chord { keys }, cx);
                    }
                }), }, cx, );
        window.focus(&self.output_field.focus_handle(cx), cx);
    }
    fn chord_for(&self, kind: ChordKind) -> &[Control] {
        match kind {
            ChordKind::Mode => &self.gamepad.config.mode_chord, ChordKind::ControlCenter => &self.gamepad.config.control_center_chord, }
    }
    fn choose_gamepad_chord_first(&mut self, kind: ChordKind, cx: &mut Context<Self>) {
        let options: Vec<SharedString> = gamepad::CHORD_CONTROLS.iter().map(|control| control.label().into()).collect();
        let picked = self.chord_for(kind).first().and_then(|first| {
                gamepad::CHORD_CONTROLS.iter().position(|control| control == first)
            }).unwrap_or(gamepad::CHORD_CONTROLS.len());
        let title = match kind {
            ChordKind::Mode => "Mode switch chord · first button", ChordKind::ControlCenter => "Control Center chord · first button", };
        self.show( Dialog::Pick {
                title: title.into(), options, picked, pick: Rc::new(move |this, ix, _, cx| {
                    if let Some(&first) = gamepad::CHORD_CONTROLS.get(ix) {
                        this.choose_gamepad_chord_second(kind, first, cx);
                    }
                }), }, cx, );
    }
    fn choose_gamepad_chord_second( &mut self, kind: ChordKind, first: Control, cx: &mut Context<Self>, ) {
        let choices: Vec<Control> = gamepad::CHORD_CONTROLS.iter().copied().filter(|control| *control != first).collect();
        let options: Vec<SharedString> = choices.iter().map(|control| control.label().into()).collect();
        let picked = self.chord_for(kind).get(1).and_then(|second| choices.iter().position(|control| control == second)).unwrap_or(choices.len());
        let name = match kind {
            ChordKind::Mode => "Mode switch", ChordKind::ControlCenter => "Control Center", };
        self.show( Dialog::Pick {
                title: format!("{name} chord · second button after {}", first.label()).into(), options, picked, pick: Rc::new(move |this, ix, _, cx| {
                    let Some(&second) = choices.get(ix) else {
                        return;
                    };
                    let other = this.chord_for(match kind {
                            ChordKind::Mode => ChordKind::ControlCenter, ChordKind::ControlCenter => ChordKind::Mode, }).to_vec();
                    if other.len() == 2
                        && ((other[0] == first && other[1] == second)
                            || (other[0] == second && other[1] == first))
                    {
                        this.note("That chord is already used for the other action", cx);
                        this.choose_gamepad_chord_second(kind, first, cx);
                        return;
                    }
                    match kind {
                        ChordKind::Mode => this.gamepad.config.mode_chord = vec![first, second], ChordKind::ControlCenter => {
                            this.gamepad.config.control_center_chord = vec![first, second]
                        }
                    }
                    this.mark_gamepad_dirty(cx);
                }), }, cx, );
    }
    fn gamepad_override_mode_dialog( &mut self, app_id: String, allow_remove: bool, cx: &mut Context<Self>, ) {
        let current = self.gamepad.config.app_overrides.get(&app_id).copied();
        let mut options: Vec<SharedString> = vec![ gamepad::AppOverrideMode::Mk.label().into(), gamepad::AppOverrideMode::Passthrough.label().into(), ];
        if allow_remove {
            options.push("Remove override (Auto)".into());
        }
        let picked = match current {
            Some(gamepad::AppOverrideMode::Mk) => 0, Some(gamepad::AppOverrideMode::Passthrough) => 1, None => options.len(), };
        self.show( Dialog::Pick {
                title: format!("{app_id} · Per-app override").into(), options, picked, pick: Rc::new(move |this, ix, _, cx| match ix {
                    0 => {
                        this.set_gamepad_override(app_id.clone(), gamepad::AppOverrideMode::Mk, cx)
                    }
                    1 => this.set_gamepad_override( app_id.clone(), gamepad::AppOverrideMode::Passthrough, cx, ), 2 if allow_remove => this.remove_gamepad_override(&app_id, cx), _ => {}
                }), }, cx, );
    }
    fn add_gamepad_override(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.output_field.update(cx, |field, cx| field.set_text(String::new(), cx));
        self.show( Dialog::TextEdit {
                title: "Add app override".into(), detail: "Enter the application ID, for example org.eden.Eden. An existing entry is updated.", valid: Rc::new(|text| gamepad::valid_app_id(text.trim())),
                save: Rc::new(|this, text, cx| {
                    let app_id = text.trim().to_owned();
                    if gamepad::valid_app_id(&app_id) {
                        this.gamepad_override_mode_dialog(app_id, false, cx);
                    }
                }), }, cx, );
        window.focus(&self.output_field.focus_handle(cx), cx);
    }
    fn set_gamepad_override( &mut self, app_id: String, mode: gamepad::AppOverrideMode, cx: &mut Context<Self>, ) {
        let previous = self.gamepad.config.app_overrides.insert(app_id.clone(), mode);
        if let Some(index) = self.gamepad.config.app_overrides.keys().position(|key| *key == app_id)
        {
            self.gamepad.focus = GamepadFocus::Override(index);
        }
        self.reveal_gamepad_focus();
        if previous != Some(mode) {
            self.mark_gamepad_dirty(cx);
        } else {
            cx.notify();
        }
    }
    fn remove_gamepad_override(&mut self, app_id: &str, cx: &mut Context<Self>) {
        if self.gamepad.config.app_overrides.remove(app_id).is_some() {
            self.gamepad.focus = GamepadFocus::OverrideAdd;
            self.reveal_gamepad_focus();
            self.mark_gamepad_dirty(cx);
        }
    }
    fn confirm_gamepad_reset(&mut self, cx: &mut Context<Self>) {
        self.show( Dialog::Confirm {
                title: "Reset gamepad layout".into(), consequence: "Every layer, both chords, the A/B layout, the deadzone and per-app overrides return to the built-in defaults.".into(), action: "Reset",
                confirm: Rc::new(|this, _, cx| {
                    this.gamepad.config = GamepadConfig::default();
                    this.gamepad.selected = Control::A;
                    this.gamepad.focus = GamepadFocus::Control(Control::A);
                    this.reveal_gamepad_focus();
                    this.mark_gamepad_dirty(cx);
                }), }, cx, );
    }
    fn import_gamepad(&mut self, cx: &mut Context<Self>) {
        let generation = self.gamepad.generation;
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true, directories: false, multiple: false, prompt: Some("Choose a gamepad layout".into()), });
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(), Ok(Ok(None)) => return, _ => {
                    let _ = this.update(cx, |view, cx| {
                        if view.screen.is_page("gamepad") {
                            view.gamepad.error = Some("Could not open the file picker".into());
                            cx.notify();
                        }
                    });
                    return;
                }
            };
            let Some(path) = path else {
                return;
            };
            let read_path = path.clone();
            let loaded = cx.background_spawn(async move { gamepad::load_file(&read_path) }).await;
            let _ = this.update(cx, |view, cx| {
                if !view.screen.is_page("gamepad") || view.gamepad.generation != generation {
                    return;
                }
                match loaded {
                    Load::Found(config) => {
                        view.gamepad.config = config;
                        view.mark_gamepad_dirty(cx);
                    }
                    Load::Missing => {
                        view.gamepad.error = Some(format!("{}: file not found", path.display()));
                        cx.notify();
                    }
                    Load::Invalid(error) => {
                        view.gamepad.error = Some(error);
                        cx.notify();
                    }
                }
            });
        }).detach();
    }
    fn export_gamepad(&mut self, cx: &mut Context<Self>) {
        let text = match self.gamepad.config.to_pretty() {
            Ok(text) => text, Err(error) => {
                self.gamepad.error = Some(error);
                cx.notify();
                return;
            }
        };
        let directory = gamepad::config_path().and_then(|path| path.parent().map(PathBuf::from)).filter(|directory| directory.is_dir()).or_else(|| {
                std::env::var_os("HOME").map(PathBuf::from).filter(|home| home.is_dir())
            }).unwrap_or_else(|| PathBuf::from("."));
        let generation = self.gamepad.generation;
        let prompt = cx.prompt_for_new_path(&directory, Some("gamepad.json"));
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path, Ok(Ok(None)) => return, _ => {
                    let _ = this.update(cx, |view, cx| {
                        if view.screen.is_page("gamepad") {
                            view.gamepad.error = Some("Could not open the file picker".into());
                            cx.notify();
                        }
                    });
                    return;
                }
            };
            let write_path = path.clone();
            let result = cx.background_spawn(async move { gamepad::write_atomic(&write_path, &text) }).await;
            let _ = this.update(cx, |view, cx| {
                if !view.screen.is_page("gamepad") || view.gamepad.generation != generation {
                    return;
                }
                match result {
                    Ok(()) => {
                        if !view.gamepad.load_failed {
                            view.gamepad.error = None;
                        }
                    }
                    Err(error) => view.gamepad.error = Some(error), }
                cx.notify();
            });
        }).detach();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn focus_neighbor(focus: GamepadFocus, dir: NavDir, swap_ab: bool, selected: Control) -> GamepadFocus {
        focus_neighbor_with_overrides(focus, dir, swap_ab, selected, 0)
    }
    fn targets() -> Vec<GamepadFocus> {
        let mut targets: Vec<GamepadFocus> = Control::ALL.iter().copied().map(GamepadFocus::Control).collect();
        targets.extend([GamepadFocus::Layer, GamepadFocus::SwapAb, GamepadFocus::ModeChord, GamepadFocus::ControlCenterChord, GamepadFocus::Deadzone, GamepadFocus::OverrideAdd, GamepadFocus::Reset, GamepadFocus::Import, GamepadFocus::Export]);
        targets
    }
    #[test]
    fn navigation_and_reachability() {
        let selected = Control::A;
        for swap_ab in [false, true] {
            let (lefts, rights) = overlay_columns(swap_ab);
            assert_eq!(lefts.len(), 13);
            assert_eq!(rights.len(), 12);
            let f = |c| GamepadFocus::Control(c);
            let cases = [ (f(lefts[0]), NavDir::Down, f(lefts[1])), (f(lefts[1]), NavDir::Up, f(lefts[0])), (f(lefts[0]), NavDir::Up, GamepadFocus::Layer), (f(lefts[12]), NavDir::Down, GamepadFocus::SwapAb),
                (f(rights[0]), NavDir::Up, GamepadFocus::Layer), (f(rights[11]), NavDir::Down, GamepadFocus::SwapAb), (f(lefts[0]), NavDir::Right, f(rights[0])), (f(rights[0]), NavDir::Left, f(lefts[0])),
                (f(lefts[12]), NavDir::Right, f(rights[11])), (f(rights[11]), NavDir::Left, f(lefts[11])), (f(lefts[4]), NavDir::Left, f(lefts[4])), (f(rights[4]), NavDir::Right, f(rights[4])), ];
            for (from, dir, to) in cases {
                assert_eq!(focus_neighbor(from, dir, swap_ab, selected), to);
            }
            let all_targets = targets();
            for control in Control::ALL {
                for dir in [NavDir::Up, NavDir::Down, NavDir::Left, NavDir::Right] {
                    assert!(all_targets.contains(&focus_neighbor(f(control), dir, swap_ab, selected)));
                }
            }
            let start = f(Control::A);
            let mut seen = HashSet::from([start]);
            let mut queue = vec![start];
            while let Some(focus) = queue.pop() {
                for dir in [NavDir::Up, NavDir::Down, NavDir::Left, NavDir::Right] {
                    let next = focus_neighbor(focus, dir, swap_ab, selected);
                    if seen.insert(next) {
                        queue.push(next);
                    }
                }
            }
            for target in all_targets {
                assert!(seen.contains(&target), "{target:?}");
            }
        }
        let selected = Control::Y;
        let (lefts, rights) = overlay_columns(false);
        let f = |c| GamepadFocus::Control(c);
        let cases = [ (GamepadFocus::SwapAb, NavDir::Down, GamepadFocus::ModeChord), (GamepadFocus::ModeChord, NavDir::Down, GamepadFocus::ControlCenterChord),
            (GamepadFocus::ControlCenterChord, NavDir::Down, GamepadFocus::Deadzone), (GamepadFocus::ControlCenterChord, NavDir::Up, GamepadFocus::ModeChord),
            (GamepadFocus::Deadzone, NavDir::Down, GamepadFocus::OverrideAdd), (GamepadFocus::OverrideAdd, NavDir::Down, GamepadFocus::Reset), (GamepadFocus::Reset, NavDir::Up, GamepadFocus::OverrideAdd),
            (GamepadFocus::Import, NavDir::Up, GamepadFocus::OverrideAdd), (GamepadFocus::Export, NavDir::Up, GamepadFocus::OverrideAdd), (GamepadFocus::Reset, NavDir::Right, GamepadFocus::Import),
            (GamepadFocus::Import, NavDir::Right, GamepadFocus::Export), (GamepadFocus::SwapAb, NavDir::Up, f(Control::Y)), (GamepadFocus::Layer, NavDir::Down, f(Control::Y)),
            (f(lefts[0]), NavDir::Up, GamepadFocus::Layer), (f(rights[0]), NavDir::Up, GamepadFocus::Layer), (f(*lefts.last().unwrap()), NavDir::Down, GamepadFocus::SwapAb),
            (f(*rights.last().unwrap()), NavDir::Down, GamepadFocus::SwapAb), (f(lefts[0]), NavDir::Right, f(rights[0])), (f(rights[0]), NavDir::Left, f(lefts[0])), ];
        for (from, dir, to) in cases {
            assert_eq!(focus_neighbor(from, dir, false, selected), to);
        }
        for (focus, island) in [(GamepadFocus::Layer, 0), (GamepadFocus::Control(Control::A), 1), (GamepadFocus::ModeChord, 2), (GamepadFocus::ControlCenterChord, 2), (GamepadFocus::Deadzone, 2), (GamepadFocus::OverrideAdd, 3), (GamepadFocus::Reset, 4)] {
            assert_eq!(focus_island(focus), island);
        }
        assert_eq!(next_layer(LayerId::Navigation), LayerId::Base);
        assert_eq!(previous_layer(LayerId::Base), LayerId::Navigation);
        assert_eq!(adjust_deadzone(0.99, true), 0.99);
        assert_eq!(adjust_deadzone(0.0, false), 0.0);
    }
    #[test]
    fn steps_sentinel_reveal_and_bounds() {
        use super::super::{clamp_pick, home::row_child_index, pick_selection, reveal_delta, sidebar_step, step_choice};
        assert_eq!(clamp_pick(1, 3), 1);
        assert_eq!(clamp_pick(3, 3), 3);
        assert_eq!(clamp_pick(9, 3), 3);
        assert_eq!(pick_selection(2, 3), Some(2));
        assert_eq!(pick_selection(3, 3), None);
        assert_eq!(step_choice(0, 3, true), 1);
        assert_eq!(step_choice(2, 3, true), 0);
        assert_eq!(step_choice(0, 3, false), 2);
        assert_eq!(step_choice(3, 3, true), 0);
        assert_eq!(step_choice(3, 3, false), 2);
        assert_eq!(step_choice(0, 0, true), 0);
        assert_eq!(sidebar_step(0, 4, true), 0);
        assert_eq!(sidebar_step(0, 4, false), 1);
        assert_eq!(sidebar_step(3, 4, false), 3);
        assert_eq!(sidebar_step(3, 4, true), 2);
        assert_eq!(reveal_delta(600.0, 650.0, 100.0, 500.0, 10.0), 160.0);
        assert_eq!(reveal_delta(50.0, 100.0, 100.0, 500.0, 10.0), -60.0);
        assert_eq!(reveal_delta(200.0, 300.0, 100.0, 500.0, 10.0), 0.0);
        assert_eq!(row_child_index(0, 1), 2);
        assert_eq!(row_child_index(1, 1), 3);
    }
    #[test]
    fn actions_highlight_and_chords() {
        for layer in LayerId::ALL {
            let entries = action_menu(layer, Control::A, &Action::None);
            for expected in [Action::AppDrawer, Action::ControlCenter] {
                assert!(entries.iter().any(|(_, choice)| matches!(choice, MenuChoice::Set(action) if *action == expected)));
            }
        }
        assert!(is_highlighted_control(Control::A, Control::A, GamepadFocus::SwapAb));
        assert!(is_highlighted_control(Control::A, Control::B, GamepadFocus::Control(Control::A)));
        assert!(!is_highlighted_control(Control::B, Control::A, GamepadFocus::Control(Control::A)));
    }
    #[test]
    fn overlay_layout_fits_without_overlapping_labels_or_clipping() {
        for swap_ab in [false, true] {
            let (labels, segments) = overlay_layout(swap_ab);
            assert_eq!(labels.len(), 25);
            assert_eq!(labels.iter().filter(|l| l.left).count(), 13);
            let top = LABEL_MARGIN + LABEL_HEIGHT / 2.0;
            let bottom = COMPOSITE_HEIGHT - LABEL_MARGIN - LABEL_HEIGHT / 2.0;
            for (side_left, count) in [(true, 13usize), (false, 12usize)] {
                let ys: Vec<f32> = labels.iter().filter(|l| l.left == side_left).map(|l| l.y).collect();
                assert_eq!(ys.len(), count);
                assert!((ys[0] - top).abs() < 0.01 && (ys[count - 1] - bottom).abs() < 0.01);
                let step = (bottom - top) / (count - 1) as f32;
                for pair in ys.windows(2) { assert!((pair[1] - pair[0] - step).abs() < 0.01 && pair[1] - pair[0] >= LABEL_HEIGHT - 0.01); }
            }
            let expected_left: Vec<Control> = LEFT_LABEL_ORDER.iter().map(|c| physical_control(*c, swap_ab)).collect();
            let actual_left: Vec<Control> = labels.iter().filter(|l| l.left).map(|l| l.control).collect();
            assert_eq!(actual_left, expected_left);
            assert_eq!(segments.len(), labels.len() * 2);
            for leader in segments.chunks(2) {
                let (d, h) = (leader[0].points, leader[1].points);
                let (dx, dy) = (d[1][0] - d[0][0], d[1][1] - d[0][1]);
                let slope = dy / dx;
                assert!(dx.abs() > 0.5 && (slope.abs() - LEADER_SLOPE_K).abs() < 1e-3);
                let left = h[1][0] < h[0][0];
                assert_eq!(slope.signum(), if left { -dy.signum() } else { dy.signum() });
                let label_edge = if left { LABEL_COLUMN_WIDTH } else { CONTROLLER_LEFT + CANVAS_WIDTH + LEADER_GUTTER };
                let elbow_x = d[1][0];
                if left { assert!(elbow_x >= label_edge - 0.01 && elbow_x <= d[0][0]); } else { assert!(elbow_x >= d[0][0] && elbow_x <= label_edge + 0.01); }
                assert!((h[0][1] - h[1][1]).abs() < 0.001 && (h[0][1] - d[1][1]).abs() < 0.001);
                assert_eq!(leader[0].control, leader[1].control);
            }
            for seg in &segments {
                for p in &seg.points { assert!(p[0] >= 0.0 && p[0] <= COMPOSITE_WIDTH + 0.01 && p[1] >= 0.0 && p[1] <= COMPOSITE_HEIGHT + 0.01); }
            }
            fn orient(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 { (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) }
            fn crosses(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
                let (o1, o2, o3, o4) = (orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b));
                o1 * o2 < -1e-6 && o3 * o4 < -1e-6
            }
            for i in 0..segments.len() {
                for j in i + 1..segments.len() {
                    if segments[i].control != segments[j].control {
                        assert!(!crosses(segments[i].points[0], segments[i].points[1], segments[j].points[0], segments[j].points[1]));
                    }
                }
            }
            assert_eq!(labels.iter().map(|l| l.control.key()).collect::<HashSet<_>>().len(), 25);
        }
    }

    #[test]
    fn override_rows_with_count() {
        let s = Control::A;
        let n = |f, d, c| focus_neighbor_with_overrides(f, d, false, s, c);
        assert_eq!(n(GamepadFocus::Deadzone, NavDir::Down, 2), GamepadFocus::Override(0));
        assert_eq!(n(GamepadFocus::Deadzone, NavDir::Down, 0), GamepadFocus::OverrideAdd);
        assert_eq!(n(GamepadFocus::Override(0), NavDir::Down, 2), GamepadFocus::Override(1));
        assert_eq!(n(GamepadFocus::Override(1), NavDir::Down, 2), GamepadFocus::OverrideAdd);
        assert_eq!(n(GamepadFocus::Override(0), NavDir::Up, 2), GamepadFocus::Deadzone);
        assert_eq!(n(GamepadFocus::OverrideAdd, NavDir::Up, 2), GamepadFocus::Override(1));
        assert_eq!(n(GamepadFocus::OverrideAdd, NavDir::Up, 0), GamepadFocus::Deadzone);
    }

}
