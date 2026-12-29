use crate::FONT;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::{EventLoop, channel};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_pointer, wl_seat::WlSeat, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, Dispatch, QueueHandle, delegate_noop, event_created_child};
use smithay_client_toolkit::reexports::protocols_misc::zwp_input_method_v2::client::zwp_input_method_manager_v2::ZwpInputMethodManagerV2;
use smithay_client_toolkit::reexports::protocols_misc::zwp_input_method_v2::client::zwp_input_method_v2::{self, ZwpInputMethodV2};
use smithay_client_toolkit::reexports::protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use smithay_client_toolkit::reexports::protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use smithay_client_toolkit::reexports::protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1};
use smithay_client_toolkit::reexports::protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1};
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use smithay_client_toolkit::reexports::protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use smithay_client_toolkit::shm::{Shm, ShmHandler, slot::SlotPool};
use smithay_client_toolkit::{delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm, registry_handlers};
use std::io::{Read, Write};
use std::os::fd::{AsFd, FromRawFd};
use std::time::{Duration, Instant};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

const W: u32 = 800;
const H: u32 = 218;
const TICK: Duration = Duration::from_millis(8);
const HOLD: Duration = Duration::from_millis(400);
const REPEAT: Duration = Duration::from_millis(80);
const CLICKED: Duration = Duration::from_millis(1500);
const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm,.?"];
const SYMBOLS: [&str; 4] = ["1234567890", "!#$%&*()+=", "`~[]{}<>\\|", ";:'\",/?^_@"];
const SPECIALS: [(&str, f32); 5] = [("Shift", 96.0), ("", 80.0), ("Space", 260.0), ("Delete", 110.0), ("Enter", 126.0)];
const UNDER: [usize; 10] = [0, 1, 1, 2, 2, 2, 3, 3, 4, 4];
const CENTRES: [usize; 5] = [0, 1, 4, 6, 8];

const CROSS: u16 = 304;
const CIRCLE: u16 = 305;
const TRIANGLE: u16 = 307;
const SQUARE: u16 = 308;
const L: u16 = 310;
const R: u16 = 311;
const SELECT: u16 = 314;
const START: u16 = 315;
const UP: u16 = 544;
const DOWN: u16 = 545;
const LEFT: u16 = 546;
const RIGHT: u16 = 547;

const FIRST_CHAR: u32 = 120;
const ESCAPE: u32 = 1;
const BACKSPACE: u32 = 14;
const ENTER: u32 = 28;
const CTRL: u32 = 29;
const ALT: u32 = 56;
const F11: u32 = 87;
const ARROW_LEFT: u32 = 105;
const END: u32 = 107;
const CTRL_MASK: u32 = 4;
const ALT_MASK: u32 = 8;

struct Web {
    registry: RegistryState,
    output: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    pool: SlotPool,
    qh: QueueHandle<Web>,
    font: fontdue::Font,
    accent: [u8; 3],
    pointer: ZwlrVirtualPointerV1,
    keyboard: ZwpVirtualKeyboardV1,
    start: Instant,
    layer: Option<LayerSurface>,
    configured: bool,
    dirty: bool,
    focused: bool,
    pending: bool,
    left: Option<Instant>,
    asked: Option<Instant>,
    symbols: bool,
    shift: bool,
    caps: bool,
    shifted: Option<Instant>,
    row: usize,
    col: usize,
    held: Vec<(u16, Instant)>,
    repeat: Instant,
    typing: Option<(char, Instant)>,
    swapped: bool,
    stick: [f32; 2],
    at: [f32; 2],
    reveal: Option<Instant>,
    address: bool,
    hidden: bool,
    ready: bool,
    aim: bool,
    press: Option<Instant>,
    dragging: bool,
    menu: bool,
}

fn gamepad(tx: channel::Sender<(u16, u16, i32)>) {
    loop {
        let found = std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten().find(|e| std::fs::read_to_string(e.path().join("device/name")).is_ok_and(|n| n.trim() == "PS3 Controller") && e.file_name().to_string_lossy().starts_with("event"));
        let file = found.and_then(|e| std::fs::File::open(std::path::Path::new("/dev/input").join(e.file_name())).ok());
        if let Some(mut f) = file {
            let mut event = [0u8; 24];
            while f.read_exact(&mut event).is_ok() {
                let code = |at: usize| u16::from_ne_bytes([event[at], event[at + 1]]);
                let value = i32::from_ne_bytes([event[20], event[21], event[22], event[23]]);
                if tx.send((code(16), code(18), value)).is_err() {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn keymap() -> String {
    let named = [(ESCAPE, "Escape"), (BACKSPACE, "BackSpace"), (ENTER, "Return"), (CTRL, "Control_L"), (ALT, "Alt_L"), (F11, "F11"), (ARROW_LEFT, "Left"), (END, "End")];
    let chars = (32..127).map(|c| (FIRST_CHAR + c - 32, format!("0x{c:x}")));
    let keys: Vec<(u32, String)> = named.map(|(k, n)| (k, n.into())).into_iter().chain(chars).collect();
    let codes: String = keys.iter().map(|(k, _)| format!("<K{k}> = {};\n", k + 8)).collect();
    let symbols: String = keys.iter().map(|(k, s)| format!("key <K{k}> {{ [ {s} ] }};\n")).collect();
    format!(
        "xkb_keymap {{\nxkb_keycodes \"pspi\" {{\nminimum = 8;\nmaximum = 255;\n{codes}}};\nxkb_types \"pspi\" {{ include \"complete\" }};\nxkb_compatibility \"pspi\" {{ include \"complete\" }};\nxkb_symbols \"pspi\" {{\n{symbols}modifier_map Control {{ <K{CTRL}> }};\nmodifier_map Mod1 {{ <K{ALT}> }};\n}};\n}};\n\0"
    )
}

fn flip(c: char) -> char {
    if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() }
}

impl Web {
    fn time(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn tap(&self, key: u32, modifier: Option<(u32, u32)>) {
        let t = self.time();
        if let Some((code, mask)) = modifier {
            self.keyboard.key(t, code, 1);
            self.keyboard.modifiers(mask, 0, 0, 0);
        }
        self.keyboard.key(t, key, 1);
        self.keyboard.key(t, key, 0);
        if let Some((code, _)) = modifier {
            self.keyboard.key(t, code, 0);
            self.keyboard.modifiers(0, 0, 0, 0);
        }
    }

    fn click(&self, button: u32, value: i32) {
        let state = if value > 0 { wl_pointer::ButtonState::Pressed } else { wl_pointer::ButtonState::Released };
        self.pointer.button(self.time(), button, state);
        self.pointer.frame();
    }

    fn point(&mut self, x: f32, y: f32) {
        self.at = [x.clamp(0.0, 799.0), y.clamp(0.0, 479.0)];
        self.pointer.motion_absolute(self.time(), self.at[0] as u32, self.at[1] as u32, W, 480);
        self.pointer.frame();
        let y = self.at[1] - (480 - H) as f32;
        self.aim = y < 0.0;
        self.dirty = true;
        if self.layer.is_none() || self.aim {
            return;
        }
        self.row = ((y - 8.0).max(0.0) / 36.0).min(4.0) as usize;
        self.col = ((self.at[0] - 60.0).max(0.0) / 68.0).min(9.0) as usize;
        if self.row == LETTERS.len() {
            let mut end = 62.0;
            let ends = SPECIALS.map(|s| {
                end += s.1 + 1.0;
                end
            });
            self.col = CENTRES[ends.iter().position(|&e| self.at[0] < e).unwrap_or(4)];
        }
    }

    fn grab(&mut self) {
        self.press = None;
        self.dragging = true;
        self.menu = false;
        if self.layer.is_none() {
            self.asked = Some(Instant::now());
        }
        self.click(272, 1);
    }

    fn put(&mut self, c: char) {
        self.tap(FIRST_CHAR + c as u32 - 32, None);
        self.shift = false;
        self.dirty = true;
    }

    fn cased(&self, c: char) -> char {
        if self.shift != self.caps { c.to_ascii_uppercase() } else { c }
    }

    fn toggle_shift(&mut self) {
        let double = self.shifted.is_some_and(|t| t.elapsed() < HOLD);
        self.shifted = Some(Instant::now());
        let was_on = self.shift || self.caps;
        self.caps = self.shift && double;
        self.shift = !was_on;
        self.dirty = true;
    }

    fn open(&mut self) {
        if self.layer.is_some() {
            return;
        }
        let surface = self.compositor.create_surface(&self.qh);
        let region = Region::new(&self.compositor).expect("no wl_region");
        surface.set_input_region(Some(region.wl_region()));
        let layer = self.layer_shell.create_layer_surface(&self.qh, surface, Layer::Overlay, Some("pspi-keyboard"), None);
        layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, H);
        let hidden = self.asked.is_some() && self.at[1] > 480.0 - H as f32 - 20.0;
        layer.set_exclusive_zone(if hidden { H as i32 } else { -1 });
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        self.layer = Some(layer);
        self.reveal = hidden.then(Instant::now);
        self.address = false;
        self.aim = false;
        self.hidden = hidden;
        self.asked = None;
        self.configured = false;
        self.dirty = true;
        self.symbols = false;
        self.shift = false;
        self.caps = false;
        self.row = 1;
        self.col = 4;
        self.typing = None;
        self.held.clear();
    }

    fn close(&mut self) {
        self.layer = None;
        self.configured = false;
        self.typing = None;
        self.held.clear();
    }

    fn step(&mut self, code: u16) {
        self.aim = self.aim && code < UP;
        let special = self.row == LETTERS.len();
        if code == UP {
            self.row = self.row.saturating_sub(1);
        }
        if code == DOWN {
            self.row = (self.row + 1).min(LETTERS.len());
        }
        if code == LEFT && !special {
            self.col = (self.col + 9) % 10;
        }
        if code == RIGHT && !special {
            self.col = (self.col + 1) % 10;
        }
        if code == LEFT && special {
            self.col = CENTRES[(UNDER[self.col] + 4) % 5];
        }
        if code == RIGHT && special {
            self.col = CENTRES[(UNDER[self.col] + 1) % 5];
        }
        self.dirty = true;
    }

    fn deleting(&self, code: u16) -> bool {
        code == SQUARE || (code == CROSS && !self.aim && self.row == LETTERS.len() && UNDER[self.col] == 3)
    }

    fn type_key(&mut self, code: u16) {
        if self.deleting(code) {
            self.tap(BACKSPACE, None);
        }
        if code == CROSS && self.row < LETTERS.len() {
            let rows = if self.symbols { SYMBOLS } else { LETTERS };
            let c = self.cased(rows[self.row].as_bytes()[self.col] as char);
            self.typing = Some((c, Instant::now()));
            self.swapped = false;
        }
        let special = if code == CROSS && self.row == LETTERS.len() { UNDER[self.col] } else { SPECIALS.len() };
        if special == 0 || code == L {
            self.toggle_shift();
        }
        if special == 1 || code == R {
            self.symbols = !self.symbols;
        }
        if special == 2 || code == TRIANGLE {
            self.put(' ');
        }
        if special == 4 || code == START {
            self.tap(ENTER, None);
        }
        if code == CIRCLE && self.address {
            self.tap(ESCAPE, None);
        }
        if code == CIRCLE {
            self.close();
        }
        self.dirty = true;
    }

    fn button(&mut self, code: u16, value: i32) {
        let now = Instant::now();
        let typed = self.typing.filter(|_| code == CROSS && value == 0);
        self.held.retain(|h| h.0 != code);
        if let Some((c, _)) = typed {
            self.typing = None;
            self.dirty = true;
            if !self.swapped {
                self.put(c);
            }
        }
        if value == 1 {
            self.held.push((code, now));
        }
        if code == SELECT && value == 1 {
            self.tap(F11, None);
        }
        if code == CROSS && value == 0 && self.press.is_some() {
            self.grab();
        }
        if code == CROSS && value == 0 && self.dragging {
            self.dragging = false;
            self.click(272, 0);
        }
        let aimed = self.layer.is_none() || self.aim;
        if code == CROSS && value == 1 && aimed {
            self.press = Some(now);
            return;
        }
        if self.layer.is_some() {
            if value == 1 {
                self.repeat = now + HOLD;
                self.step(code);
                self.type_key(code);
            }
            return;
        }
        if code == SQUARE {
            self.menu = true;
            self.click(273, value);
        }
        if code == CIRCLE && value == 1 && self.menu {
            self.menu = false;
            self.tap(ESCAPE, None);
            return;
        }
        if code == CIRCLE && value == 1 {
            self.tap(ARROW_LEFT, Some((ALT, ALT_MASK)));
        }
        if code == TRIANGLE && value == 1 {
            self.open();
        }
        if code == START && value == 1 {
            self.tap(FIRST_CHAR + 'l' as u32 - 32, Some((CTRL, CTRL_MASK)));
            self.open();
            self.address = true;
        }
    }

    fn event(&mut self, kind: u16, code: u16, value: i32) {
        if !self.ready {
            return;
        }
        if kind == 1 {
            self.button(code, value);
        }
        if kind == 3 && code < 2 {
            let offset = (value - 127) as f32 / 87.0;
            let past = (offset.abs() - 0.18).max(0.0) / 0.82;
            self.stick[code as usize] = past.min(1.0).powi(2) * offset.signum();
        }
    }

    fn busy(&self) -> bool {
        !self.held.is_empty() || self.stick != [0.0; 2] || self.left.is_some() || self.press.is_some() || self.asked.is_some() || self.reveal.is_some()
    }

    fn tick(&mut self, dt: f32) {
        let now = Instant::now();
        if self.left.is_some_and(|t| t.elapsed() > Duration::from_millis(300)) {
            self.left = None;
            self.close();
        }
        let settled = self.asked.is_some_and(|t| t.elapsed() > Duration::from_millis(250));
        if settled && self.focused {
            self.open();
        }
        if self.asked.is_some_and(|t| t.elapsed() > CLICKED) {
            self.asked = None;
        }
        let down = |code: u16| self.held.iter().find(|h| h.0 == code).map_or(0.0, |h| 120.0 + 580.0 * (h.1.elapsed().as_secs_f32() / 0.8).min(1.0));
        let mut speed = self.stick.map(|s| s * 800.0);
        let mut scroll = 0.0;
        if self.layer.is_none() {
            speed[0] += down(RIGHT) - down(LEFT);
            speed[1] += down(DOWN) - down(UP);
            scroll = (down(R) - down(L)) * 1.6 * dt;
        }
        if self.press.is_some_and(|t| t.elapsed() >= HOLD) {
            self.press = None;
            self.menu = true;
            self.click(273, 1);
            self.click(273, 0);
        }
        if speed != [0.0; 2] && self.press.is_some() {
            self.grab();
        }
        if speed != [0.0; 2] {
            self.point(self.at[0] + speed[0] * dt, self.at[1] + speed[1] * dt);
        }
        if self.reveal.is_some_and(|t| t.elapsed() > Duration::from_millis(200)) {
            self.reveal = None;
            self.tap(END, None);
        }
        if scroll != 0.0 {
            self.pointer.axis_source(wl_pointer::AxisSource::Continuous);
            self.pointer.axis(self.time(), wl_pointer::Axis::VerticalScroll, scroll as f64);
            self.pointer.frame();
        }
        if self.layer.is_none() {
            return;
        }
        let swap = self.typing.filter(|(c, t)| c.is_ascii_alphabetic() && t.elapsed() >= HOLD && !self.swapped);
        if let Some((c, _)) = swap {
            self.put(flip(c));
            self.swapped = true;
        }
        let again = self.held.last().map(|h| h.0).filter(|&c| now >= self.repeat && (c >= UP || self.deleting(c)));
        if let Some(code) = again {
            self.repeat = now + REPEAT;
            self.step(code);
            if self.deleting(code) {
                self.tap(BACKSPACE, None);
            }
        }
        if self.configured && self.dirty {
            self.draw();
        }
    }

    fn draw(&mut self) {
        self.dirty = false;
        let mut px = Pixmap::new(W, H).unwrap();
        px.fill(Color::from_rgba8(14, 16, 21, if self.hidden { 255 } else { 225 }));
        let [r, g, b] = self.accent.map(|c| (c as f32 * 0.8) as u8);
        let accent = Color::from_rgba8(r, g, b, 255);
        let key = |px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: Color| {
            let k = 8.0;
            let mut pb = PathBuilder::new();
            pb.move_to(x + k, y);
            pb.line_to(x + w - k, y);
            pb.quad_to(x + w, y, x + w, y + k);
            pb.line_to(x + w, y + h - k);
            pb.quad_to(x + w, y + h, x + w - k, y + h);
            pb.line_to(x + k, y + h);
            pb.quad_to(x, y + h, x, y + h - k);
            pb.line_to(x, y + k);
            pb.quad_to(x, y, x + k, y);
            let mut paint = Paint::default();
            paint.set_color(c);
            paint.anti_alias = true;
            px.fill_path(&pb.finish().unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
        };
        let font = &self.font;
        let width = |s: &str, size: f32| s.chars().map(|c| font.metrics(c, size).advance_width).sum::<f32>();
        let text = |px: &mut Pixmap, s: &str, x: f32, cy: f32, size: f32, alpha: f32| {
            let base = (cy + size * 0.36).round() as i32;
            let mut pen = x;
            for c in s.chars() {
                let (m, bmp) = font.rasterize(c, size);
                let (gx, gy) = ((pen + m.xmin as f32).round() as i32, base - m.height as i32 - m.ymin);
                for (i, v) in bmp.iter().enumerate() {
                    let at = ((gy + (i / m.width) as i32) * W as i32 + gx + (i % m.width) as i32) as usize * 4;
                    let a = *v as f32 / 255.0 * alpha;
                    for d in px.data_mut()[at..at + 4].iter_mut() {
                        *d = (*d as f32 + (255.0 - *d as f32) * a) as u8;
                    }
                }
                pen += m.advance_width;
            }
        };
        let mut line = Paint::default();
        line.set_color(Color::from_rgba8(255, 255, 255, 38));
        px.fill_rect(Rect::from_xywh(0.0, 0.0, W as f32, 1.0).unwrap(), &line, Transform::identity(), None);

        let rows = if self.symbols { SYMBOLS } else { LETTERS };
        for (j, row) in rows.iter().enumerate() {
            for (i, c) in row.chars().enumerate() {
                let (x, y) = (60.0 + i as f32 * 68.0, 8.0 + j as f32 * 36.0);
                let on = !self.aim && (j, i) == (self.row, self.col);
                let held = self.typing.filter(|_| on && self.swapped).map(|t| flip(t.0));
                let label = held.unwrap_or(self.cased(c)).to_string();
                let size = if on { 23.0 } else { 20.0 };
                key(&mut px, x + 2.5, y + 2.5, 63.0, 31.0, if on { accent } else { Color::from_rgba8(255, 255, 255, 26) });
                text(&mut px, &label, x + 34.0 - width(&label, size) / 2.0, y + 18.0, size, 0.95);
            }
        }
        let mut x = 62.0;
        for (i, (name, w)) in SPECIALS.iter().enumerate() {
            let mut label = *name;
            if i == 0 && self.caps {
                label = "Caps";
            }
            if i == 1 {
                label = if self.symbols { "abc" } else { "#+=" };
            }
            let lit = i == 0 && (self.shift || self.caps);
            let mut fill = Color::from_rgba8(255, 255, 255, if lit { 110 } else { 41 });
            if !self.aim && self.row == LETTERS.len() && UNDER[self.col] == i {
                fill = accent;
            }
            key(&mut px, x, 156.0, w - 5.0, 31.0, fill);
            text(&mut px, label, x + w / 2.0 - 2.5 - width(label, 14.0) / 2.0, 171.5, 14.0, 0.95);
            x += w + 1.0;
        }

        let hints = [("cross", "Type, hold for Aa"), ("square", "Delete"), ("triangle", "Space"), ("L", "Shift"), ("R", "Symbols"), ("Start", "Enter"), ("circle", "Close")];
        let glyph = |k: &str| if k.len() > 5 || k == "cross" { 16.0 } else { width(k, 12.0) + 14.0 };
        let total: f32 = hints.iter().map(|(k, l)| glyph(k) + 5.0 + width(l, 13.0) + 18.0).sum::<f32>() - 18.0;
        let (mut x, cy) = ((W as f32 - total) / 2.0, 203.0);
        for (k, l) in hints {
            let cx = x + 8.0;
            let mut pb = PathBuilder::new();
            let mut color = Color::from_rgba8(143, 180, 255, 255);
            if k == "cross" {
                pb.move_to(cx - 5.0, cy - 5.0);
                pb.line_to(cx + 5.0, cy + 5.0);
                pb.move_to(cx + 5.0, cy - 5.0);
                pb.line_to(cx - 5.0, cy + 5.0);
            }
            if k == "square" {
                pb.push_rect(Rect::from_xywh(cx - 5.0, cy - 5.0, 10.0, 10.0).unwrap());
                color = Color::from_rgba8(240, 160, 208, 255);
            }
            if k == "triangle" {
                pb.move_to(cx, cy - 6.0);
                pb.line_to(cx + 6.5, cy + 5.0);
                pb.line_to(cx - 6.5, cy + 5.0);
                pb.close();
                color = Color::from_rgba8(127, 224, 184, 255);
            }
            if k == "circle" {
                pb.push_circle(cx, cy, 5.5);
                color = Color::from_rgba8(255, 154, 154, 255);
            }
            let mut paint = Paint::default();
            paint.set_color(color);
            let shape = pb.finish();
            if let Some(path) = &shape {
                px.stroke_path(path, &paint, &Stroke { width: 2.0, ..Default::default() }, Transform::identity(), None);
            }
            if shape.is_none() {
                key(&mut px, x, cy - 9.0, glyph(k), 18.0, Color::from_rgba8(255, 255, 255, 51));
                text(&mut px, k, x + 7.0, cy, 12.0, 0.95);
            }
            x += glyph(k) + 5.0;
            text(&mut px, l, x, cy, 13.0, 0.75);
            x += width(l, 13.0) + 18.0;
        }

        let (buffer, canvas) = self.pool.create_buffer(W as i32, H as i32, W as i32 * 4, wl_shm::Format::Argb8888).expect("no shm buffer");
        for (d, s) in canvas.chunks_exact_mut(4).zip(px.data().chunks_exact(4)) {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
        let layer = self.layer.as_ref().unwrap();
        layer.wl_surface().damage_buffer(0, 0, W as i32, H as i32);
        buffer.attach_to(layer.wl_surface()).expect("buffer busy");
        layer.commit();
    }
}

pub fn run() {
    let conn = Connection::connect_to_env().expect("no Wayland display");
    let (globals, queue) = registry_queue_init::<Web>(&conn).expect("no registry");
    let qh = queue.handle();
    let mut event_loop: EventLoop<Web> = EventLoop::try_new().expect("no event loop");
    WaylandSource::new(conn, queue).insert(event_loop.handle()).expect("no Wayland source");
    let (tx, rx) = channel::channel();
    std::thread::spawn(move || gamepad(tx));
    event_loop
        .handle()
        .insert_source(rx, |event, _, web: &mut Web| {
            if let channel::Event::Msg((kind, code, value)) = event {
                web.event(kind, code, value);
            }
        })
        .expect("no input source");
    let seat: WlSeat = globals.bind(&qh, 1..=1, ()).expect("no seat");
    let pointers: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=1, ()).expect("no virtual pointer");
    let keyboards: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).expect("no virtual keyboard");
    let methods: ZwpInputMethodManagerV2 = globals.bind(&qh, 1..=1, ()).expect("no input method");
    let _toplevels: ZwlrForeignToplevelManagerV1 = globals.bind(&qh, 1..=3, ()).expect("no toplevel manager");
    let _method = methods.get_input_method(&seat, &qh, ());
    let keyboard = keyboards.create_virtual_keyboard(&seat, &qh, ());
    let map = keymap();
    let mut file = unsafe { std::fs::File::from_raw_fd(libc::memfd_create(c"keymap".as_ptr(), libc::MFD_CLOEXEC)) };
    file.write_all(map.as_bytes()).expect("cannot write the keymap");
    keyboard.keymap(1, file.as_fd(), map.len() as u32);
    let shm = Shm::bind(&globals, &qh).expect("no wl_shm");
    let now = Instant::now();
    let mut web = Web {
        registry: RegistryState::new(&globals),
        output: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh).expect("no wl_compositor"),
        layer_shell: LayerShell::bind(&globals, &qh).expect("no layer shell"),
        pool: SlotPool::new((W * H * 4) as usize, &shm).expect("no shm pool"),
        shm,
        pointer: pointers.create_virtual_pointer(Some(&seat), &qh, ()),
        keyboard,
        qh,
        font: fontdue::Font::from_bytes(std::fs::read(FONT).expect("cannot read font"), fontdue::FontSettings::default()).expect("invalid font"),
        accent: crate::accent(),
        start: now,
        layer: None,
        configured: false,
        dirty: false,
        focused: false,
        pending: false,
        left: None,
        asked: None,
        symbols: false,
        shift: false,
        caps: false,
        shifted: None,
        row: 1,
        col: 4,
        held: vec![],
        repeat: now,
        typing: None,
        swapped: false,
        stick: [0.0; 2],
        at: [400.0, 240.0],
        reveal: None,
        address: false,
        hidden: false,
        ready: false,
        aim: false,
        press: None,
        dragging: false,
        menu: false,
    };
    let mut last = now;
    loop {
        let busy = web.busy();
        event_loop.dispatch(busy.then_some(TICK), &mut web).expect("event loop failed");
        let dt = if busy { last.elapsed().as_secs_f32().min(0.05) } else { 0.0 };
        last = Instant::now();
        web.tick(dt);
    }
}

impl Dispatch<ZwpInputMethodV2, ()> for Web {
    fn event(web: &mut Self, _: &ZwpInputMethodV2, event: zwp_input_method_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if matches!(event, zwp_input_method_v2::Event::Activate) {
            web.pending = true;
        }
        if matches!(event, zwp_input_method_v2::Event::Deactivate) {
            web.pending = false;
        }
        if matches!(event, zwp_input_method_v2::Event::Done) {
            if web.pending && web.asked.is_some() {
                web.open();
            }
            if web.pending {
                web.left = None;
            }
            if web.focused && !web.pending && web.layer.is_some() {
                web.left = Some(Instant::now());
            }
            web.focused = web.pending;
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for Web {
    fn event(_: &mut Self, _: &ZwlrForeignToplevelManagerV1, _: zwlr_foreign_toplevel_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(Web, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for Web {
    fn event(web: &mut Self, _: &ZwlrForeignToplevelHandleV1, event: zwlr_foreign_toplevel_handle_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let browser = matches!(event, zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } if app_id.contains("firefox"));
        if browser && !web.ready {
            web.ready = true;
            web.point(400.0, 240.0);
        }
    }
}

delegate_noop!(Web: ignore WlSeat);
delegate_noop!(Web: ZwlrVirtualPointerManagerV1);
delegate_noop!(Web: ZwlrVirtualPointerV1);
delegate_noop!(Web: ZwpVirtualKeyboardManagerV1);
delegate_noop!(Web: ZwpVirtualKeyboardV1);
delegate_noop!(Web: ZwpInputMethodManagerV2);

impl CompositorHandler for Web {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for Web {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for Web {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.close();
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        self.configured = true;
        self.dirty = true;
    }
}

impl ShmHandler for Web {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Web {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers!(OutputState);
}

delegate_compositor!(Web);
delegate_layer!(Web);
delegate_output!(Web);
delegate_shm!(Web);
delegate_registry!(Web);
