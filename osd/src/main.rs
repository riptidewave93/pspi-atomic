mod web;

use serde::Deserialize;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::reexports::calloop::{EventLoop, channel};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_shm, wl_surface};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use smithay_client_toolkit::shm::{Shm, ShmHandler, slot::SlotPool};
use smithay_client_toolkit::{delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm, registry_handlers};
use std::time::{Duration, Instant};
use tiny_skia::{Color, IntSize, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

const W: u32 = 300;
const H: u32 = 92;
const PAD: f32 = 18.0;
const FADE_IN: f32 = 0.12;
const HOLD: f32 = 1.2;
const FADE_OUT: f32 = 0.3;
const FONT: &str = "/usr/share/fonts/rsms-inter-fonts/Inter-SemiBold.ttf";
const PALETTE: [&str; 12] = [
    "#2f5d9e", "#8a3a6e", "#3f7f4a", "#c0607e", "#1f8a80", "#c8902a", "#1679b0", "#d0603e", "#7f8a2e", "#b4521e", "#5a4c94", "#a3243a",
];

#[derive(Deserialize, Default)]
struct Theme {
    color: Option<String>,
    palette: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
struct Config {
    #[serde(default)]
    theme: Theme,
}

#[derive(Deserialize, Default)]
struct Settings {
    color: Option<String>,
}

struct Osd {
    registry: RegistryState,
    output: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    pool: SlotPool,
    qh: QueueHandle<Osd>,
    font: fontdue::Font,
    layer: Option<LayerSurface>,
    configured: bool,
    since: Instant,
    last: Instant,
    level: u32,
    muted: bool,
    bright: bool,
    phones: bool,
    accent: [u8; 3],
    bar: f32,
    drawn: Option<(f32, f32, u32, bool, bool, bool, [u8; 3])>,
}

fn accent() -> [u8; 3] {
    let home = std::env::var("HOME").unwrap_or_default();
    let xdg = std::env::var("XDG_CONFIG_HOME").unwrap_or(format!("{home}/.config"));
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let cfg: Config = toml::from_str(&read("/usr/share/pspi-launcher/config.toml")).unwrap_or_default();
    let settings: Settings = toml::from_str(&read(&format!("{xdg}/pspi-launcher/settings.toml"))).unwrap_or_default();
    let palette = cfg.theme.palette.filter(|p| !p.is_empty()).unwrap_or(PALETTE.map(String::from).to_vec());
    let month = unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm.tm_mon as usize
    };
    let hex = settings.color.or(cfg.theme.color).filter(|c| !c.is_empty()).unwrap_or(palette[month % palette.len()].clone());
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x808080);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

impl Osd {
    fn show(&mut self, line: String) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.first() == Some(&"output") {
            std::thread::spawn(|| std::process::Command::new("/usr/libexec/pspi/volume").arg("output").status());
            return;
        }
        let bright = words.first() == Some(&"bright");
        let Some(level) = words.get(bright as usize).and_then(|w| w.parse::<u32>().ok()) else {
            return;
        };
        self.accent = accent();
        self.level = level;
        self.muted = words.contains(&"muted");
        self.phones = words.contains(&"phones");
        self.bright = bright;
        self.last = Instant::now();
        if self.layer.is_some() {
            return;
        }
        let surface = self.compositor.create_surface(&self.qh);
        let region = Region::new(&self.compositor).expect("no wl_region");
        surface.set_input_region(Some(region.wl_region()));
        let layer = self.layer_shell.create_layer_surface(&self.qh, surface, Layer::Overlay, Some("pspi-osd"), None);
        layer.set_anchor(Anchor::BOTTOM);
        layer.set_size(W, H);
        layer.set_margin(0, 0, 28, 0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        self.layer = Some(layer);
        self.configured = false;
        self.since = self.last;
        self.bar = -1.0;
        self.drawn = None;
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let out = now.duration_since(self.last).as_secs_f32() - HOLD;
        if out > FADE_OUT {
            self.layer = None;
            self.configured = false;
        }
        if !self.configured {
            return;
        }
        let alpha = (now.duration_since(self.since).as_secs_f32() / FADE_IN).min(1.0) * (1.0 - out / FADE_OUT).min(1.0);
        let full = if self.bright { 8 } else { 100 };
        let target = self.level.min(full) as f32 / full as f32;
        self.bar += (target - self.bar) * 0.35;
        let near = (target - self.bar).abs() < 0.002;
        if near || self.bar < 0.0 {
            self.bar = target;
        }
        let key = (alpha, self.bar, self.level, self.muted, self.bright, self.phones, self.accent);
        if self.drawn == Some(key) {
            return;
        }
        self.drawn = Some(key);

        let mut px = Pixmap::new(W, H).unwrap();
        let cy = H as f32 / 2.0;
        let (x0, x1) = (PAD, W as f32 - PAD);
        let h = H as f32 - PAD * 2.0;
        let stroke = |px: &mut Pixmap, pts: &[(f32, f32)], width: f32, c: Color| {
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0].0, pts[0].1);
            for p in &pts[1..] {
                pb.line_to(p.0, p.1);
            }
            let mut paint = Paint::default();
            paint.set_color(c);
            let s = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            px.stroke_path(&pb.finish().unwrap(), &paint, &s, Transform::identity(), None);
        };
        for i in 0..8 {
            let grow = i as f32 * 2.0;
            stroke(&mut px, &[(x0 + h / 2.0, cy + 3.0), (x1 - h / 2.0, cy + 3.0)], h + grow, Color::from_rgba8(0, 0, 0, 7));
        }
        stroke(&mut px, &[(x0 + h / 2.0, cy), (x1 - h / 2.0, cy)], h + 2.0, Color::from_rgba8(255, 255, 255, 26));
        stroke(&mut px, &[(x0 + h / 2.0, cy), (x1 - h / 2.0, cy)], h, Color::from_rgba8(14, 16, 21, 176));

        let white = Color::from_rgba8(255, 255, 255, 240);
        let ix = x0 + 34.0;
        let mut pb = PathBuilder::new();
        if self.bright {
            pb.push_circle(ix, cy, 3.5);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                stroke(&mut px, &[(ix + cos * 7.5, cy + sin * 7.5), (ix + cos * 10.0, cy + sin * 10.0)], 2.0, white);
            }
        }
        if self.phones {
            pb.push_rect(Rect::from_xywh(ix - 11.5, cy + 1.0, 4.0, 8.0).unwrap());
            pb.push_rect(Rect::from_xywh(ix + 7.5, cy + 1.0, 4.0, 8.0).unwrap());
            let band: Vec<(f32, f32)> = (0..=16).map(|i| std::f32::consts::PI * (1.0 + i as f32 / 16.0)).map(|a| (ix + 9.5 * a.cos(), cy + 2.0 + 9.5 * a.sin())).collect();
            stroke(&mut px, &band, 2.2, white);
        }
        if !self.bright && !self.phones {
            pb.move_to(ix - 10.0, cy - 3.5);
            pb.line_to(ix - 5.5, cy - 3.5);
            pb.line_to(ix + 0.5, cy - 8.5);
            pb.line_to(ix + 0.5, cy + 8.5);
            pb.line_to(ix - 5.5, cy + 3.5);
            pb.line_to(ix - 10.0, cy + 3.5);
            pb.close();
        }
        let path = pb.finish().unwrap();
        let mut paint = Paint::default();
        paint.set_color(white);
        px.fill_path(&path, &paint, tiny_skia::FillRule::Winding, Transform::identity(), None);
        px.stroke_path(&path, &paint, &Stroke { width: 2.0, line_join: LineJoin::Round, ..Default::default() }, Transform::identity(), None);
        for (r, min) in [(6.0, 1), (11.0, 50)] {
            let wave = !self.muted && !self.bright && !self.phones && self.level >= min;
            if !wave {
                continue;
            }
            let arc: Vec<(f32, f32)> = (0..=12).map(|i| (i as f32 / 12.0 - 0.5) * 1.75).map(|a| (ix + 1.0 + r * a.cos(), cy + r * a.sin())).collect();
            stroke(&mut px, &arc, 2.2, white);
        }
        if self.muted && self.phones {
            stroke(&mut px, &[(ix - 12.0, cy - 10.0), (ix + 12.0, cy + 10.0)], 2.2, white);
        }
        if self.muted && !self.phones {
            stroke(&mut px, &[(ix + 5.0, cy - 4.5), (ix + 14.0, cy + 4.5)], 2.2, white);
            stroke(&mut px, &[(ix + 5.0, cy + 4.5), (ix + 14.0, cy - 4.5)], 2.2, white);
        }

        let (bx0, bx1) = (x0 + 60.0, x1 - 82.0);
        let [r, g, b] = self.accent.map(|c| (c as f32 * 0.8 + 51.0) as u8);
        let fill = if self.muted { Color::from_rgba8(255, 255, 255, 90) } else { Color::from_rgba8(r, g, b, 255) };
        let steps = if self.bright { 8 } else { 1 };
        let gap = 10.0;
        let len = (bx1 - bx0 - gap * (steps - 1) as f32) / steps as f32;
        for i in 0..steps {
            let s0 = bx0 + i as f32 * (len + gap);
            let part = (self.bar * steps as f32 - i as f32).clamp(0.0, 1.0);
            stroke(&mut px, &[(s0, cy), (s0 + len, cy)], 6.0, Color::from_rgba8(255, 255, 255, 46));
            if part > 0.0 {
                stroke(&mut px, &[(s0, cy), (s0 + len * part, cy)], 6.0, fill);
            }
        }

        let text = if self.bright { format!("{}/8", self.level) } else { format!("{}%", self.level) };
        let size = 18.0;
        let width: f32 = text.chars().map(|c| self.font.metrics(c, size).advance_width).sum();
        let base = (cy + self.font.metrics('8', size).height as f32 / 2.0).round();
        let mut cover = vec![0u8; (W * H) as usize];
        let mut pen = x1 - 20.0 - width;
        for c in text.chars() {
            let (m, bmp) = self.font.rasterize(c, size);
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = base as i32 - m.height as i32 - m.ymin;
            for (i, v) in bmp.iter().enumerate() {
                let (x, y) = (gx + (i % m.width) as i32, gy + (i / m.width) as i32);
                if let Some(p) = cover.get_mut((y * W as i32 + x) as usize) {
                    *p = *v;
                }
            }
            pen += m.advance_width;
        }
        let mask = Mask::from_vec(cover, IntSize::from_wh(W, H).unwrap()).unwrap();
        let mut paint = Paint::default();
        paint.set_color(if self.muted { Color::from_rgba8(255, 255, 255, 140) } else { white });
        px.fill_rect(Rect::from_xywh(0.0, 0.0, W as f32, H as f32).unwrap(), &paint, Transform::identity(), Some(&mask));

        let (buffer, canvas) = self.pool.create_buffer(W as i32, H as i32, W as i32 * 4, wl_shm::Format::Argb8888).expect("no shm buffer");
        let a = (alpha * 255.0) as u32;
        for (d, s) in canvas.chunks_exact_mut(4).zip(px.data().chunks_exact(4)) {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]].map(|v| (v as u32 * a / 255) as u8));
        }
        let layer = self.layer.as_ref().unwrap();
        layer.wl_surface().damage_buffer(0, 0, W as i32, H as i32);
        buffer.attach_to(layer.wl_surface()).expect("buffer busy");
        layer.commit();
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("web") {
        return web::run();
    }
    let conn = Connection::connect_to_env().expect("no Wayland display");
    let (globals, queue) = registry_queue_init::<Osd>(&conn).expect("no registry");
    let qh = queue.handle();
    let mut event_loop: EventLoop<Osd> = EventLoop::try_new().expect("no event loop");
    WaylandSource::new(conn, queue).insert(event_loop.handle()).expect("no Wayland source");
    let (tx, rx) = channel::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    event_loop
        .handle()
        .insert_source(rx, |event, _, osd: &mut Osd| {
            if let channel::Event::Msg(line) = event {
                osd.show(line);
            }
        })
        .expect("no input source");
    let shm = Shm::bind(&globals, &qh).expect("no wl_shm");
    let now = Instant::now();
    let mut osd = Osd {
        registry: RegistryState::new(&globals),
        output: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh).expect("no wl_compositor"),
        layer_shell: LayerShell::bind(&globals, &qh).expect("no layer shell"),
        pool: SlotPool::new((W * H * 4) as usize, &shm).expect("no shm pool"),
        shm,
        qh,
        font: fontdue::Font::from_bytes(std::fs::read(FONT).expect("cannot read font"), fontdue::FontSettings::default()).expect("invalid font"),
        layer: None,
        configured: false,
        since: now,
        last: now,
        level: 0,
        muted: false,
        bright: false,
        phones: false,
        accent: [0; 3],
        bar: 0.0,
        drawn: None,
    };
    loop {
        let timeout = osd.layer.as_ref().map(|_| Duration::from_millis(16));
        event_loop.dispatch(timeout, &mut osd).expect("event loop failed");
        osd.tick();
    }
}

impl CompositorHandler for Osd {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for Osd {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for Osd {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.layer = None;
        self.configured = false;
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        self.configured = true;
    }
}

impl ShmHandler for Osd {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Osd {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers!(OutputState);
}

delegate_compositor!(Osd);
delegate_layer!(Osd);
delegate_output!(Osd);
delegate_shm!(Osd);
delegate_registry!(Osd);
