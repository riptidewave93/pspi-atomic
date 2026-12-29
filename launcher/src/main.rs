mod datetime;
mod display;
mod bt;
mod country;
mod gfx;
mod intro;
mod keyboard;
mod library;
mod music;
mod player;
mod picker;
mod power;
mod sound;
mod system;
mod update;
mod usb;
mod wifi;

use glow::HasContext;
use sdl2::controller::{Axis, Button};
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::time::Instant;

#[derive(Deserialize)]
struct Config {
    font: Option<String>,
    start: Option<String>,
    #[serde(default)]
    theme: Theme,
    categories: Vec<Item>,
    #[serde(default)]
    power: Vec<Item>,
}

#[derive(Deserialize, Serialize, Default)]
struct Settings {
    color: Option<String>,
    image: Option<String>,
    waves: Option<String>,
    clock_12h: Option<bool>,
    date_numeric: Option<bool>,
    date_order: Option<String>,
    date_year: Option<bool>,
    bluetooth: Option<bool>,
}

#[derive(Deserialize, Default)]
struct Theme {
    color: Option<String>,
    palette: Option<Vec<String>>,
    image: Option<String>,
    waves: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
struct Item {
    name: String,
    #[serde(default)]
    info: String,
    #[serde(default)]
    icon: String,
    command: Option<String>,
    #[serde(default)]
    items: Vec<Item>,
    #[serde(default)]
    setting: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    games: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    home_quits: bool,
    #[serde(skip)]
    key: String,
    #[serde(skip)]
    level: Option<f32>,
}

const PALETTE: [&str; 12] = [
    "#2f5d9e", "#8a3a6e", "#3f7f4a", "#c0607e", "#1f8a80", "#c8902a", "#1679b0", "#d0603e", "#7f8a2e", "#b4521e", "#5a4c94", "#a3243a",
];
const ANCHOR: f32 = 266.0;
const SWIPE_X: f32 = 90.0;
const SWIPE_Y: f32 = 48.0;
const PICKS: [&str; 3] = ["colors", "images", "waves"];
const STYLES: [(&str, &str); 8] = [
    ("Off", "No waves"),
    ("Silk", "Layered sheet and lines"),
    ("Wisp", "Thin wisps drifting low"),
    ("Dune", "One calm, solid wave"),
    ("Ribbon", "Fine strands with sparkles"),
    ("Veil", "Wide translucent light bands"),
    ("Neon", "Bright glowing curves"),
    ("Dust", "Drifting dust with glints"),
];
const FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
const KEYS: [(Keycode, char); 9] = [
    (Keycode::Left, 'l'),
    (Keycode::Right, 'r'),
    (Keycode::Up, 'u'),
    (Keycode::Down, 'd'),
    (Keycode::Return, 'a'),
    (Keycode::KpEnter, 'a'),
    (Keycode::Escape, 'b'),
    (Keycode::Backspace, 'b'),
    (Keycode::Home, 'h'),
];
const BUTTONS: [(Button, char); 11] = [
    (Button::DPadLeft, 'l'),
    (Button::DPadRight, 'r'),
    (Button::DPadUp, 'u'),
    (Button::DPadDown, 'd'),
    (Button::A, 'a'),
    (Button::B, 'b'),
    (Button::X, 'x'),
    (Button::Y, 'y'),
    (Button::LeftShoulder, '<'),
    (Button::RightShoulder, '>'),
    (Button::Start, 's'),
];
const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn local_time() -> libc::tm {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        libc::tzset();
        libc::localtime_r(&t, &mut tm);
        tm
    }
}

fn rgb(hex: &str) -> [f32; 3] {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x808080);
    [(v >> 16) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

fn battery() -> Option<(f32, bool)> {
    let root = std::env::var("PSPI_ROOT").unwrap_or_default();
    let supplies = std::fs::read_dir(format!("{root}/sys/class/power_supply")).ok()?;
    let dir = supplies.flatten().map(|e| e.path()).filter(|p| std::fs::read_to_string(p.join("type")).is_ok_and(|t| t.trim() == "Battery")).min()?;
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok();
    let level = read("capacity")?.trim().parse::<f32>().ok()? / 100.0;
    let charging = read("status").is_some_and(|s| s.trim() == "Charging");
    Some((level.clamp(0.0, 1.0), charging))
}

fn list<'a>(cats: &'a [Item], cat: usize, path: &[usize], depth: usize) -> &'a [Item] {
    let mut items = &cats[cat].items[..];
    for &i in &path[..depth] {
        items = &items[i].items;
    }
    items
}

fn media(dir: &std::path::Path, from: &Item) -> Vec<Item> {
    let mut items = vec![];
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let ext = file.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        let folder = entry.file_type().is_ok_and(|t| t.is_dir());
        let inside = if folder && !name.starts_with('.') { media(&file, from) } else { vec![] };
        if !inside.is_empty() {
            let info = if inside.len() == 1 { "1 item".into() } else { format!("{} items", inside.len()) };
            items.push(Item { name: name.clone(), info, icon: "folder".into(), items: inside, ..Default::default() });
        }
        if !folder && !name.starts_with('.') && from.extensions.contains(&ext) {
            let stem = file.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            let command = from.command.as_ref().map(|c| format!("{c} \"$1\""));
            items.push(Item { name: stem, icon: from.icon.clone(), command, setting: from.setting.clone(), key: file.to_string_lossy().into_owned(), home_quits: from.home_quits, ..Default::default() });
        }
    }
    items.sort_by_key(|i| (i.items.is_empty(), i.name.to_lowercase()));
    items
}

fn scan(cats: &mut [Item]) {
    let root = std::env::var("PSPI_ROOT").unwrap_or_default();
    for c in cats.iter_mut().filter(|c| !c.folder.is_empty()) {
        let dir = format!("{root}/var/mnt/data/{}", c.folder);
        let _ = std::fs::create_dir(&dir);
        c.items = media(dir.as_ref(), c);
        if c.items.is_empty() {
            c.items.push(Item { name: "Nothing here yet".into(), info: format!("Copy files to the {} folder", c.folder), icon: "folder".into(), ..Default::default() });
        }
    }
    for system in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| !i.games.is_empty()) {
        let cmd = format!("{} \"$1\"", system.command.clone().unwrap_or_default());
        let dir = format!("{root}/var/mnt/data/roms/{}", system.games);
        let _ = std::fs::create_dir(&dir);
        let mut games = vec![];
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let file = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let ext = file.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            let eboot = file.join("EBOOT.PBP");
            if system.extensions.contains(&ext) && file.is_file() {
                let stem = file.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                games.push(Item { name: stem, info: name.clone(), icon: "disc".into(), command: Some(cmd.clone()), key: file.to_string_lossy().into_owned(), home_quits: system.home_quits, ..Default::default() });
            }
            if system.extensions.iter().any(|x| x == "pbp") && eboot.is_file() {
                games.push(Item { name: name.clone(), info: format!("{name}/EBOOT.PBP"), icon: "disc".into(), command: Some(cmd.clone()), key: eboot.to_string_lossy().into_owned(), home_quits: system.home_quits, ..Default::default() });
            }
        }
        games.sort_by_key(|g| g.name.to_lowercase());
        system.items = games;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let fullscreen = args.iter().any(|a| a == "--fullscreen");
    let shot = flag("--screenshot");
    let frames: Option<u32> = flag("--frames").and_then(|s| s.parse().ok());
    let script: Vec<char> = flag("--keys").unwrap_or_default().chars().collect();
    let home = std::env::var("HOME").unwrap_or_default();
    let xdg = std::env::var("XDG_CONFIG_HOME").unwrap_or(format!("{home}/.config"));
    let candidates = ["/usr/share/pspi-launcher/config.toml", "config.toml"];
    let path = flag("--config").or_else(|| candidates.into_iter().find(|p| std::path::Path::new(p).exists()).map(String::from)).expect("no config.toml found");
    let cfg: Config = toml::from_str(&std::fs::read_to_string(&path).expect("cannot read config")).expect("invalid config");
    let mut cats = cfg.categories;

    let month = flag("--month").and_then(|m| m.parse::<usize>().ok()).unwrap_or(local_time().tm_mon as usize + 1);
    let palette: Vec<String> = cfg.theme.palette.unwrap_or(PALETTE.iter().map(|s| s.to_string()).collect());
    let monthly = palette[(month + 11) % palette.len()].clone();
    let settings_path = format!("{xdg}/pspi-launcher/settings.toml");
    let mut settings: Settings = std::fs::read_to_string(&settings_path).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default();
    let mut chosen = settings.color.clone().or(cfg.theme.color).unwrap_or_default();
    let mut photo = settings.image.clone().or(cfg.theme.image).unwrap_or_default();
    let mut style = settings.waves.clone().or(cfg.theme.waves).unwrap_or("Silk".into());
    let mut base = rgb(if chosen.is_empty() { &monthly } else { &chosen });
    let folder = format!("{}/var/mnt/data/backgrounds", std::env::var("PSPI_ROOT").unwrap_or_default());

    let mut swatches = vec![Item { name: "Monthly".into(), info: "Follows the month".into(), icon: "clock".into(), ..Default::default() }];
    for (i, hex) in palette.iter().enumerate() {
        let name = MONTH_NAMES.get(i).map_or(format!("Color {}", i + 1), |m| m.to_string());
        swatches.push(Item { name, icon: "swatch".into(), color: hex.clone(), key: hex.clone(), ..Default::default() });
    }
    swatches.push(Item { name: "Custom".into(), info: "Pick any color".into(), icon: "palette".into(), setting: "custom".into(), key: "custom".into(), ..Default::default() });
    let none = Item { name: "None".into(), info: "Color only".into(), icon: "close".into(), ..Default::default() };
    let styles = STYLES.map(|(name, info)| Item { name: name.into(), info: info.into(), icon: "wave".into(), key: name.into(), ..Default::default() });
    let theme = vec![
        Item { name: "Color".into(), info: "Swatches or a custom color".into(), icon: "palette".into(), setting: "colors".into(), items: swatches, ..Default::default() },
        Item { name: "Image".into(), info: "A picture from the backgrounds folder".into(), icon: "picture".into(), setting: "images".into(), items: vec![none.clone()], ..Default::default() },
        Item { name: "Waves".into(), info: "Wave style, or off".into(), icon: "wave".into(), setting: "waves".into(), items: styles.to_vec(), ..Default::default() },
    ];
    for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "color") {
        item.items = theme.clone();
    }

    sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    let sdl = sdl2::init().unwrap();
    let video = sdl.video().unwrap();
    let attr = video.gl_attr();
    attr.set_context_profile(sdl2::video::GLProfile::GLES);
    attr.set_context_version(2, 0);
    let mut builder = video.window("Launcher", 800, 480);
    builder.opengl().resizable().allow_highdpi();
    if fullscreen {
        builder.fullscreen_desktop();
    }
    let window = builder.build().unwrap();
    let _ctx = window.gl_create_context().unwrap();
    let _ = video.gl_set_swap_interval(1);
    sdl.mouse().show_cursor(false);
    video.text_input().stop();
    let gl = unsafe { glow::Context::from_loader_function(|s| video.gl_get_proc_address(s) as *const _) };
    let mut intro = intro::Intro::new(&gl, frames.is_none() || args.iter().any(|a| a == "--intro"), window.drawable_size());
    let mut up = false;
    let mut gfx = gfx::Gfx::new(gl);
    let pads = sdl.game_controller().unwrap();
    scan(&mut cats);
    let data = cfg.font.map(|p| std::fs::read(p).expect("cannot read font")).unwrap_or(FONT.to_vec());
    let font = fontdue::Font::from_bytes(data, fontdue::FontSettings::default()).expect("invalid font");
    let mut pump = sdl.event_pump().unwrap();

    let mut atlas: Option<gfx::Atlas> = None;
    let mut controllers = vec![];
    let mut cat = cats.iter().position(|c| Some(&c.name) == cfg.start.as_ref()).unwrap_or(0);
    let mut memory = vec![0; cats.len()];
    let mut path = vec![0];
    let mut cat_pos = cat as f32;
    let mut pos = vec![0.0f32];
    let mut depth = 0.0f32;
    let mut held: Option<(char, f32)> = None;
    let mut sticks = std::collections::HashMap::<u32, (f32, f32, Option<char>)>::new();
    let mut time = 0.0f32;
    let mut last = Instant::now();
    let mut frame = 0u32;
    let mut verts: Vec<f32> = Vec::with_capacity(32768);
    let mut charge = battery();
    let mut power = power::Power::new(cfg.power);
    let mut home: Option<f32> = None;
    let mut finger: Option<(i64, f32, f32, bool)> = None;
    let mut later: Vec<char> = vec![];
    let mut child: Option<std::process::Child> = None;
    let mut covered = false;
    let mut closable = false;
    let mut opening: Option<(String, String)> = None;
    let mut polled = 0.0f32;
    let mut signal = wifi::radio();
    let (radio_tx, radio_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        if radio_tx.send(wifi::radio()).is_err() {
            break;
        }
    });
    let mut net = wifi::Wifi::new();
    let mut bt = bt::Bluetooth::new(settings.bluetooth == Some(true));
    let mut sound = sound::Sound::new();
    let mut usb = usb::Usb::new();
    let mut system = system::System::new();
    let mut update = update::Update::new();
    let mut datetime = datetime::DateTime::new();
    let mut display = display::Display::new();
    let mut music = music::Music::new();
    let mut player = player::Player::new();
    let mut flow = 0.0f32;
    let mut pace = 1.0f32;
    let mut picker: Option<picker::Picker> = None;
    let (tx, rx) = std::sync::mpsc::channel::<(String, Option<image::RgbImage>)>();
    let mut loaded = String::new();
    let mut loading = false;
    let mut picture: Option<glow::Texture> = None;

    'run: loop {
        let fixed = frames.is_some();
        if fixed {
            std::thread::sleep(std::time::Duration::from_micros(16667).saturating_sub(last.elapsed()));
        }
        let dt = if fixed { 1.0 / 60.0 } else { last.elapsed().as_secs_f32().min(0.1) };
        last = Instant::now();
        time += dt;
        frame += 1;

        let mut queue = std::mem::take(&mut later);
        let mut tapped = (0.0, 0.0);
        let size = window.size();
        let wide = size.0 as f32 / size.1 as f32 * 480.0;
        for e in pump.poll_iter() {
            if let Event::Quit { .. } = e {
                break 'run;
            }
            if let Event::Window { win_event: WindowEvent::FocusLost, .. } = e {
                covered |= child.is_some();
            }
            if let Event::Window { win_event: WindowEvent::FocusGained, .. } = e {
                covered = false;
                opening = None;
            }
            if let Event::KeyDown { keycode: Some(k), .. } = e {
                queue.extend(KEYS.iter().filter(|(key, _)| *key == k).map(|(_, c)| *c));
            }
            if let Event::FingerDown { finger_id, x, y, .. } = e {
                finger = finger.or(Some((finger_id, x * wide, y * 480.0, false)));
            }
            if let Event::FingerMotion { finger_id, x, y, .. } = e {
                if let Some(f) = finger.as_mut().filter(|f| f.0 == finger_id) {
                    let (dx, dy) = (x * wide - f.1, y * 480.0 - f.2);
                    let sideways = dx.abs() > SWIPE_X && dx.abs() > dy.abs();
                    let upright = dy.abs() > SWIPE_Y && dy.abs() >= dx.abs();
                    if sideways {
                        queue.push(if dx > 0.0 { 'l' } else { 'r' });
                    }
                    if upright {
                        queue.push(if dy > 0.0 { 'u' } else { 'd' });
                    }
                    if sideways || upright {
                        *f = (finger_id, x * wide, y * 480.0, true);
                    }
                }
            }
            if let Event::FingerUp { finger_id, .. } = e {
                if let Some(f) = finger.take_if(|f| f.0 == finger_id).filter(|f| !f.3) {
                    tapped = (f.1, f.2);
                    queue.push('t');
                }
            }
            if let Event::ControllerDeviceAdded { which, .. } = e {
                controllers.extend(pads.open(which).ok());
            }
            if let Event::ControllerButtonDown { button, .. } = e {
                for (_, c) in BUTTONS.iter().filter(|(b, _)| *b == button) {
                    queue.push(*c);
                    let dir = "lrudx".contains(*c);
                    if dir {
                        held = Some((*c, time + 0.38));
                    }
                }
            }
            if let Event::ControllerButtonDown { button: Button::Guide, .. } = e {
                home = Some(time + 0.6);
            }
            if let Event::ControllerButtonUp { button: Button::Guide, .. } = e {
                home = None;
            }
            if let Event::ControllerButtonUp { button, .. } = e {
                let released = BUTTONS.iter().any(|(b, c)| *b == button && held.map(|h| h.0) == Some(*c));
                if released {
                    held = None;
                }
            }
            if let Event::ControllerAxisMotion { axis, value, which, .. } = e {
                let axes = sticks.entry(which).or_default();
                let v = value as f32 / 32767.0;
                if axis == Axis::LeftX {
                    axes.0 = v;
                }
                if axis == Axis::LeftY {
                    axes.1 = v;
                }
                let horizontal = axes.0.abs() >= axes.1.abs();
                let threshold = if axes.2.is_some() { 0.35 } else { 0.55 };
                let strong = axes.0.abs().max(axes.1.abs()) > threshold;
                let positive = if horizontal { axes.0 > 0.0 } else { axes.1 > 0.0 };
                let dir = strong.then(|| [['u', 'd'], ['l', 'r']][horizontal as usize][positive as usize]);
                let changed = dir != axes.2;
                if changed {
                    axes.2 = dir;
                    held = dir.map(|d| (d, time + 0.38));
                    queue.extend(dir);
                }
            }
        }
        music.update();
        if let Some(c) = child.as_mut() {
            queue.clear();
            held = None;
            finger = None;
            if home.take().is_some() && closable {
                unsafe { libc::kill(-(c.id() as i32), libc::SIGTERM) };
            }
            if matches!(c.try_wait(), Ok(None)) {
                if covered {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
            } else {
                child = None;
                opening = None;
                sticks.clear();
            }
        }
        if let Some((c, next)) = held {
            if time >= next {
                queue.push(c);
                held = Some((c, next + 0.09));
            }
        }
        if home.is_some_and(|t| time >= t) {
            home = None;
            queue.push('h');
        }
        let scripted = frame % 10 == 0 && (frame / 10) as usize <= script.len();
        if scripted {
            queue.push(script[(frame / 10) as usize - 1]);
        }

        let pressed = queue.iter().any(|k| *k != '.');
        let mut save = false;
        for key in queue {
            let item = power.item().or(list(&cats, cat, &path, path.len() - 1).get(path[path.len() - 1]));
            if display.key(item, key, &mut path, &mut pos) {
                power.row = None;
                continue;
            }
            let item = list(&cats, cat, &path, path.len() - 1).get(path[path.len() - 1]);
            let sharing = key == 'a' && !player.active() && item.is_some_and(|i| i.setting == "usb");
            if sharing {
                music.stop();
                player.release();
            }
            if !player.active() && usb.key(item, key) {
                continue;
            }
            if key == 't' {
                later.extend(power.tap(tapped, wide));
            }
            if power.key(key) {
                continue;
            }
            if player.key(key, tapped, wide, &mut later, &mut music) {
                continue;
            }
            if net.typing(key, &mut path, &mut pos) {
                continue;
            }
            if bt.typing(key) {
                continue;
            }
            if let Some(p) = picker.as_mut() {
                let outcome = p.key(key);
                if outcome == keyboard::Outcome::Done {
                    chosen = p.hex();
                    settings.color = Some(chosen.clone());
                    save = true;
                    path.pop();
                    pos.pop();
                }
                if outcome != keyboard::Outcome::Typing {
                    picker = None;
                }
                continue;
            }
            let d = path.len() - 1;
            if sound.key(list(&cats, cat, &path, d).get(path[d]), key) {
                continue;
            }
            if datetime.key(list(&cats, cat, &path, d).get(path[d]), key, &mut settings, &mut save, &mut path, &mut pos) {
                continue;
            }
            music.key(key);
            if key == 'a' && list(&cats, cat, &path, d).get(path[d]).is_some_and(|i| player.open(&i.setting, &music)) {
                continue;
            }
            system.key(list(&cats, cat, &path, d).get(path[d]), key);
            if update.key(list(&cats, cat, &path, d).get(path[d]), key, &mut path, &mut pos) {
                continue;
            }
            let about = (key == 'a' || key == 'r') && list(&cats, cat, &path, d).get(path[d]).is_some_and(|i| i.setting == "about");
            if about {
                let root = std::env::var("PSPI_ROOT").unwrap_or_default();
                let release = std::fs::read_to_string(format!("{root}/usr/lib/os-release")).unwrap_or_default();
                let field = |k: &str| release.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim_matches('"').to_string());
                let row = |name: String, info: &str, icon: &str| Item { name, info: info.into(), icon: icon.into(), ..Default::default() };
                let mut rows = vec![
                    row(format!("Launcher {}+{}", env!("CARGO_PKG_VERSION"), env!("BUILD_VERSION")), "Launcher version, build time and commit", "info"),
                    row(field("IMAGE_VERSION").map_or("OS version unknown".into(), |v| format!("OS {v}")), "OS image build time and commit", "info"),
                    row(field("PRETTY_NAME").unwrap_or("Fedora version unknown".into()), "Base system", "info"),
                ];
                for (label, mount, own) in [("Storage", "/var/mnt/data", true), ("System", "/sysroot", false)] {
                    let dir = format!("{root}{mount}");
                    let dev = |p: &std::path::Path| std::fs::metadata(p).ok().map(|m| m.dev());
                    let mounted = !own || dev(dir.as_ref()) != std::path::Path::new(&dir).parent().and_then(dev);
                    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
                    let c = std::ffi::CString::new(dir).unwrap_or_default();
                    let ok = mounted && unsafe { libc::statvfs(c.as_ptr(), &mut st) } == 0;
                    let gb = |n: f64| if n < 1e10 { format!("{:.1} GB", n / 1e9) } else { format!("{:.0} GB", n / 1e9) };
                    let mut name = format!("{label} not mounted");
                    if ok {
                        name = format!("{label} free/total: {} / {}", gb(st.f_bavail as f64 * st.f_frsize as f64), gb(st.f_blocks as f64 * st.f_frsize as f64));
                    }
                    rows.push(row(name, mount, "folder"));
                }
                for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "about") {
                    item.items = rows.clone();
                }
            }
            let relist = d > 0 && (key == 'a' || key == 'r') && list(&cats, cat, &path, d)[path[d]].setting == "images";
            if relist {
                let mut files: Vec<String> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                files.retain(|f| [".png", ".jpg", ".jpeg"].iter().any(|x| f.to_lowercase().ends_with(x)));
                files.sort();
                let mut pictures = vec![none.clone()];
                pictures.extend(files.into_iter().map(|f| Item { name: f.clone(), icon: "picture".into(), key: f, ..Default::default() }));
                for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).flat_map(|i| i.items.iter_mut()).filter(|i| i.setting == "images") {
                    item.items = pictures.clone();
                }
            }
            let items = list(&cats, cat, &path, d);
            let sel = path[d];
            let top = d == 0;
            let horizontal = key == 'l' || key == 'r';
            let switch = top && horizontal;
            let cancel = key == 'a' && items.get(sel).is_some_and(|i| i.setting == "cancel");
            let back = !top && (key == 'b' || key == 'l' || cancel);
            let enter = key == 'a' || (!top && key == 'r');
            if switch {
                memory[cat] = sel;
                cat = (cat as isize + if key == 'l' { -1 } else { 1 }).clamp(0, cats.len() as isize - 1) as usize;
                path = vec![memory[cat]];
                pos = vec![memory[cat] as f32];
            }
            if back {
                path.pop();
                pos.pop();
            }
            if key == 't' {
                let col = (wide * 0.24).max(150.0);
                let dy = tapped.1 - ANCHOR;
                let row = if dy.abs() < 36.0 { 0 } else { ((dy - 24.0 * dy.signum()) / 48.0).round() as isize };
                let bar = tapped.1 < 170.0;
                let side = ((tapped.0 - col) / 112.0).round() as isize;
                let hit = (0..items.len() as isize).contains(&(sel as isize + row));
                if bar && top {
                    later.extend(std::iter::repeat_n(if side < 0 { 'l' } else { 'r' }, side.unsigned_abs()));
                }
                if bar && !top {
                    later.push('b');
                }
                if !bar && hit {
                    later.extend(std::iter::repeat_n(if row < 0 { 'u' } else { 'd' }, row.unsigned_abs()));
                    later.push('a');
                }
            }
            let up = key == 'u' && sel > 0;
            let down = key == 'd' && sel + 1 < items.len();
            if up {
                path[d] -= 1;
            }
            if down {
                path[d] += 1;
            }
            let kind = if top { None } else { PICKS.iter().position(|k| *k == list(&cats, cat, &path, d - 1)[path[d - 1]].setting) };
            let item = items.get(sel);
            let custom = enter && item.is_some_and(|i| i.setting == "custom");
            let value = item.map(|i| i.key.clone()).unwrap_or_default();
            let pick = kind.filter(|_| enter && !custom);
            if pick == Some(0) {
                chosen = value.clone();
                settings.color = Some(value.clone());
            }
            if pick == Some(1) {
                photo = value.clone();
                settings.image = Some(value.clone());
            }
            if pick == Some(2) {
                style = value.clone();
                settings.waves = Some(value);
            }
            if pick.is_some() {
                save = true;
                path.pop();
                pos.pop();
            }
            if custom {
                picker = Some(picker::Picker::new(rgb(if chosen.is_empty() { &monthly } else { &chosen }).map(|c| (c * 255.0).round() as u8)));
            }
            let opens = enter && item.is_some_and(|i| !i.items.is_empty());
            let launch = item.filter(|i| i.games.is_empty() && (key == 'a' || i.setting != "reset")).and_then(|i| i.command.clone().map(|c| (c, i.key.clone(), i.home_quits))).filter(|_| enter && !opens);
            if opens {
                let custom = !chosen.is_empty() && !palette.contains(&chosen);
                let current = [if custom { "custom" } else { chosen.as_str() }, photo.as_str(), style.as_str()];
                let at = item.and_then(|i| PICKS.iter().position(|k| *k == i.setting));
                let start = at.and_then(|k| item.and_then(|i| i.items.iter().position(|s| s.key == current[k]))).or(item.and_then(|i| datetime.start(i))).unwrap_or(0);
                path.push(start);
                pos.push(start as f32);
            }
            if let Some(i) = item {
                net.act(i, key, opens, &mut path, &mut pos);
            }
            if let Some(on) = item.and_then(|i| bt.act(i, key, &mut path, &mut pos)) {
                settings.bluetooth = Some(on);
                save = true;
            }
            if let Some((cmd, arg, quits)) = launch {
                let game = !arg.is_empty();
                if game {
                    music.stop();
                }
                match std::process::Command::new("sh").arg("-c").arg(&cmd).arg("sh").arg(&arg).process_group(0).spawn() {
                    Ok(c) => child = Some(c),
                    Err(e) => eprintln!("launch failed: {cmd}: {e}"),
                }
                covered = !game && !quits;
                closable = quits;
                opening = item.map(|i| (i.icon.clone(), format!("Opening {:.40}", i.name))).filter(|_| child.is_some() && !covered);
            }
            if switch {
                scan(&mut cats[cat..=cat]);
                if cats[cat].items.iter().any(|i| i.setting == "playing") {
                    player.refresh();
                }
                path[0] = path[0].min(cats[cat].items.len().saturating_sub(1));
            }
        }

        if save {
            let dir = std::path::Path::new(&settings_path).parent().map_or(Ok(()), std::fs::create_dir_all);
            let saved = dir.and_then(|_| std::fs::write(&settings_path, toml::to_string(&settings).unwrap_or_default()));
            if let Err(e) = saved {
                eprintln!("cannot save {settings_path}: {e}");
            }
        }

        net.update(&mut cats, cat, &mut path, &mut pos, time, signal);
        bt.update(&mut cats, cat, &mut path, &mut pos, time);
        sound.update(&mut cats, cat, &mut path, time);
        system.update(&mut cats);
        update.update(&mut cats, cat, &mut path, &mut pos, time);
        datetime.update(&mut cats, cat, &path, time, &settings);
        display.update(&mut cats, cat, &path);
        player.update(&gfx, &music);
        if usb.update(&mut cats, time) {
            loaded.clear();
            player.refresh();
        }

        let ease = 1.0 - (-dt * 11.0).exp();
        let d = path.len() - 1;
        let kind = if d > 0 { PICKS.iter().position(|k| *k == list(&cats, cat, &path, d - 1)[path[d - 1]].setting) } else { None };
        let hover = list(&cats, cat, &path, d).get(path[d]).filter(|i| i.setting != "custom").map(|i| i.key.as_str());
        let shown = hover.filter(|_| kind == Some(0)).unwrap_or(chosen.as_str());
        let wave = hover.filter(|_| kind == Some(2)).unwrap_or(style.as_str());
        let want = hover.filter(|_| kind == Some(1)).unwrap_or(photo.as_str()).to_string();
        let mut target = rgb(if shown.is_empty() { &monthly } else { shown });
        if let Some(p) = &picker {
            target = p.rgb.map(|c| c as f32 / 255.0);
        }
        if let Some(c) = player.tint() {
            target = c;
        }
        let lively = player.playing && music.playing();
        pace += (if lively { 6.0 } else { 1.0 } - pace) * ease * 0.15;
        flow += dt * pace;
        let waves = STYLES.iter().position(|s| s.0 == wave).unwrap_or(1) as f32;
        if !loading && want != loaded {
            loading = true;
            let (tx, file) = (tx.clone(), std::path::Path::new(&folder).join(&want));
            std::thread::spawn(move || {
                let decoded = std::panic::catch_unwind(|| image::open(&file).map(|i| i.resize_to_fill(800, 480, image::imageops::FilterType::Triangle).to_rgb8()));
                let img = decoded.ok().filter(|_| !want.is_empty()).and_then(|r| r.map_err(|e| eprintln!("cannot load background {}: {e}", file.display())).ok());
                let _ = tx.send((want, img));
            });
        }
        if let Ok((name, img)) = rx.try_recv() {
            loading = false;
            loaded = name;
            let gl = &gfx.gl;
            unsafe {
                if let Some(old) = picture.take() {
                    gl.delete_texture(old);
                }
                picture = img.map(|img| gfx.texture(&img));
            }
        }
        for (b, t) in base.iter_mut().zip(target) {
            *b += (t - *b) * ease * 0.6;
        }
        cat_pos += (cat as f32 - cat_pos) * ease;
        depth += ((path.len() - 1) as f32 - depth) * ease;
        for (p, &target) in pos.iter_mut().zip(&path) {
            *p += (target as f32 - *p) * ease;
        }

        let res = window.drawable_size();
        let s = res.1 as f32 / 480.0;
        let stale = atlas.as_ref().is_none_or(|a| (a.scale - s).abs() > 0.01);
        if stale {
            if let Some(old) = atlas.take() {
                unsafe { glow::HasContext::delete_texture(&gfx.gl, old.tex) };
            }
            atlas = Some(gfx.atlas(&font, s));
        }
        let a = atlas.as_mut().unwrap();
        a.base = base;
        let a = &*a;
        let vw = res.0 as f32 / s;
        let pulse = 0.8 + 0.2 * (time * 2.2).sin();
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
        let col = (vw * 0.24).max(150.0);
        let bar = 104.0;
        let step = 130.0;
        let xo = -depth * step;
        let deep = depth.min(1.0);
        verts.clear();
        let mut pictures = vec![];

        for (i, c) in cats.iter().enumerate() {
            let d = i as f32 - cat_pos;
            if player.active() {
                break;
            }
            let near = (1.0 - d.abs()).max(0.0);
            let x = col + xo + d * 112.0 + d.signum() * (1.0 - near) * 14.0;
            let alpha = (0.55 + 0.45 * near) * (1.0 - deep * (1.0 - near));
            gfx::icon(&mut verts, a, &c.icon, x, bar, 46.0 + 22.0 * near, white(alpha), near * 0.32 * pulse);
            gfx::text(&mut verts, a, &c.name, x, bar + 50.0, 1, 1.0, white(near * (1.0 - deep)), 0.5);
        }

        for l in (0..path.len()).filter(|_| !player.active()) {
            let items = list(&cats, cat, &path, l);
            let x = col + l as f32 * step + xo;
            let parent = (depth - l as f32).clamp(0.0, 1.0);
            let arrive = (1.0 - (l as f32 - depth)).clamp(0.0, 1.0);
            let kind = if l > 0 { PICKS.iter().position(|k| *k == list(&cats, cat, &path, l - 1)[path[l - 1]].setting) } else { None };
            let custom = !chosen.is_empty() && !palette.contains(&chosen);
            let using = kind.map(|k| [if custom { "custom" } else { chosen.as_str() }, photo.as_str(), style.as_str()][k]);
            for (i, it) in items.iter().enumerate() {
                let d = i as f32 - pos[l];
                let near = (1.0 - d.abs()).max(0.0);
                let y = ANCHOR + d * 48.0 + d.clamp(-1.0, 1.0) * 24.0 + (1.0 - arrive) * 30.0;
                let current = i == path[l];
                let keep = if current { 1.0 - parent * 0.4 } else { 1.0 - parent };
                let vis = ((y - bar - 66.0) / 34.0).clamp(0.0, 1.0) * ((500.0 - y) / 50.0).clamp(0.0, 1.0);
                if vis <= 0.0 {
                    continue;
                }
                let empty = !it.games.is_empty() && it.items.is_empty();
                let dim = if empty { 0.4 } else { 1.0 };
                let alpha = (0.45 + 0.55 * near) * keep * vis * arrive * dim;
                let label = alpha * (1.0 - parent);
                gfx::icon(&mut verts, a, &it.icon, x, y, 38.0 + 18.0 * near, white(alpha), near * 0.28 * pulse * (1.0 - parent) * dim);
                if !it.color.is_empty() {
                    let c = rgb(&it.color);
                    gfx::icon(&mut verts, a, "swatch", x, y, (38.0 + 18.0 * near) * 0.8, [c[0], c[1], c[2], alpha], 0.0);
                }
                let track = music.track().map_or("Nothing playing".into(), |t| format!("{} by {}", t.title, t.artist));
                let mut info = if using == Some(it.key.as_str()) { "In use" } else { &it.info };
                if it.setting == "playing" {
                    info = &track;
                }
                if empty {
                    info = "No games found";
                }
                let w = gfx::text(&mut verts, a, &it.name, x + 38.0 + 6.0 * near, y - 8.0 * near, 0, 0.6 + 0.18 * near, white(label), 0.0);
                if let Some(level) = it.level {
                    let r = [x + 60.0 + w, y - 12.0 * near - 3.0, 220.0, 6.0];
                    gfx::rounded(&mut verts, a, r, 3.0, white(label * 0.25));
                    gfx::rounded(&mut verts, a, [r[0], r[1], (r[2] * level).max(6.0), r[3]], 3.0, white(label));
                }
                gfx::text(&mut verts, a, info, x + 45.0, y + 17.0, 1, 0.9, white(label * near * 0.75), 0.0);
            }
        }

        let crumbs: Vec<&str> = (0..path.len() - 1).map(|l| list(&cats, cat, &path, l)[path[l]].name.as_str()).collect();
        let trail = format!("{}  /  {}", cats[cat].name, crumbs.join("  /  "));
        gfx::text(&mut verts, a, &trail, 22.0, 52.0, 1, 0.95, white(if player.active() { 0.0 } else { 0.8 * deep }), 0.0);
        player.draw(&mut verts, &mut pictures, a, vw, ease, time, &music);

        let (clock, date) = datetime::format(&settings, &local_time());
        let w = gfx::text(&mut verts, a, &clock, 22.0, 24.0, 1, 1.15, white(0.95), 0.0);
        gfx::text(&mut verts, a, &date, 36.0 + w, 24.0, 1, 0.95, white(0.7), 0.0);
        if time - polled > 5.0 {
            charge = battery();
            polled = time;
        }
        while let Ok(s) = radio_rx.try_recv() {
            signal = s;
        }
        let mut right = vw - 34.0;
        if let Some((level, charging)) = charge {
            let low = level <= 0.15 && !charging;
            let fill = if low { [1.0, 0.42, 0.36, 0.95] } else { white(0.85) };
            let half = 13.0;
            gfx::icon(&mut verts, a, "battery", right, 24.0, half * 2.0, white(0.85), 0.0);
            gfx::quad(&mut verts, [right - 0.72 * half, 24.0 - 0.28 * half, 1.32 * half * level.max(0.08), 0.56 * half], a.icons["solid"].0, fill);
            if charging {
                gfx::text(&mut verts, a, "+", right - half - 4.0, 24.0, 1, 0.95, white(0.85), 1.0);
            }
            right -= half + 10.0 + if charging { 12.0 } else { 0.0 };
        }
        if let Some((off, bars)) = signal {
            let x = right - 12.0;
            if off {
                gfx::icon(&mut verts, a, "wifioff", x, 24.0, 24.0, white(0.6), 0.0);
            }
            if !off {
                gfx::icon(&mut verts, a, "signal3", x, 24.0, 24.0, white(0.2), 0.0);
            }
            if bars > 0 {
                gfx::icon(&mut verts, a, ["signal1", "signal2", "signal3"][bars - 1], x, 24.0, 24.0, white(0.95), 0.0);
            }
        }
        if !player.playing && !player.typing() {
            music.draw(&mut verts, a, vw);
        }
        net.draw(&mut verts, a, vw, time, ease, deep);
        bt.draw(&mut verts, a, vw, time, ease, deep);
        if let Some(p) = picker.as_mut() {
            p.draw(&mut verts, a, vw, time, ease);
        }
        datetime.draw(&mut verts, a, vw, ease, &settings);
        usb.draw(&mut verts, a, vw, time, ease, base);
        power.draw(&mut verts, a, vw, ease);
        if let Some((icon, label)) = &opening {
            let w = gfx::text(&mut vec![], a, label, 0.0, 0.0, 1, 1.0, [0.0; 4], 0.0);
            let x = (vw - w - 80.0) / 2.0;
            gfx::panel(&mut verts, a, [x, 378.0, w + 80.0, 56.0], 28.0, 1.0);
            gfx::icon(&mut verts, a, icon, x + 32.0, 406.0, 24.0, white(0.6 + 0.4 * (time * 4.0).sin()), 0.0);
            gfx::text(&mut verts, a, label, x + 54.0, 406.0, 1, 1.0, white(0.95), 0.0);
        }
        if display.draw(&mut verts, a, vw) && !fixed {
            std::thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }

        if let Some(i) = intro.as_mut() {
            gfx.reveal = i.step(dt, pressed, loaded == photo, &mut verts);
        }
        gfx.draw(res, (vw, 480.0), flow % (200.0 * std::f32::consts::PI), base, waves, picture.filter(|_| player.tint().is_none()), a.tex, &verts, &pictures);

        if let Some(i) = intro.take_if(|i| i.done()) {
            i.finish(&gfx.gl);
        }
        if let Some(i) = &intro {
            i.draw(&gfx.gl, res);
        }

        let done = frames.is_some_and(|n| frame >= n);
        let every = shot.as_ref().is_some_and(|s| s.contains('%'));
        if (done || every) && shot.is_some() {
            let (w, h) = (res.0 as usize, res.1 as usize);
            let mut px = vec![0u8; w * h * 4];
            unsafe {
                glow::HasContext::read_pixels(&gfx.gl, 0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            }
            let rows: Vec<u8> = px.chunks(w * 4).rev().flatten().copied().collect();
            let file = std::fs::File::create(shot.as_ref().unwrap().replace('%', &format!("{frame:03}"))).expect("cannot create screenshot");
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.write_header().unwrap().write_image_data(&rows).unwrap();
        }
        if intro.as_ref().is_some_and(|i| i.hidden) {
            std::thread::sleep(std::time::Duration::from_millis(16));
        } else {
            window.gl_swap_window();
            if !up {
                intro::shown();
                up = true;
            }
        }
        if done {
            break;
        }
    }
}
