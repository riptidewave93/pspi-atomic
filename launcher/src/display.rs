use crate::{Item, gfx, list};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

const LEVELS: u8 = 8;
const DEFAULT_DIM: &str = "300";
const DIMS: [(&str, &str); 5] = [("0", "Off"), ("60", "1 minute"), ("120", "2 minutes"), ("300", "5 minutes"), ("600", "10 minutes")];

pub struct Display {
    level: Option<u8>,
    dim: String,
    off: bool,
    blank: bool,
    dirty: bool,
}

fn send(line: &str) {
    let fifo = format!("{}/run/pspi-gamepad/control", std::env::var("PSPI_ROOT").unwrap_or_default());
    let sent = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&fifo).and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
    if let Err(e) = sent {
        eprintln!("cannot send {line} to {fifo}: {e}");
    }
}

impl Display {
    pub fn new() -> Display {
        Display { level: None, dim: String::new(), off: false, blank: false, dirty: true }
    }

    pub fn key(&mut self, item: Option<&Item>, key: char, path: &mut Vec<usize>, pos: &mut Vec<f32>) -> bool {
        if self.off {
            send("wake");
            return true;
        }
        let act = item.map_or("", |i| i.setting.as_str());
        let enter = key == 'a' || key == 'r';
        let slide = act == "brightness" && (key == 'l' || key == 'r');
        let open = act == "dims" && enter;
        let pick = act == "dim" && enter;
        let sleep = act == "screenoff" && key == 'a';
        if let Some(level) = self.level.filter(|_| slide) {
            let next = if key == 'l' { level - 1 } else { level + 1 };
            send(&format!("bright {}", next.clamp(1, LEVELS)));
        }
        if open {
            let at = DIMS.iter().position(|d| d.0 == self.dim).unwrap_or(0);
            path.push(at);
            pos.push(at as f32);
        }
        if pick {
            send(&format!("dim {}", item.map_or("", |i| i.key.as_str())));
            path.pop();
            pos.pop();
        }
        if sleep {
            send("off");
        }
        slide || open || pick || sleep
    }

    pub fn update(&mut self, cats: &mut [Item], cat: usize, path: &[usize]) {
        let root = std::env::var("PSPI_ROOT").unwrap_or_default();
        self.off = std::path::Path::new(&format!("{root}/run/pspi-gamepad/off")).exists();
        let open = path.len() > 1 && list(cats, cat, path, 0)[path[0]].setting == "display";
        if open || self.dirty {
            let level = std::fs::read(format!("{root}/dev/shm/my_shm")).ok().and_then(|b| b.get(4).map(|s| (s & 7) + 1));
            let dim = std::fs::read_to_string(format!("{root}/var/lib/pspi-gamepad/dim")).unwrap_or(DEFAULT_DIM.into()).trim().to_string();
            self.dirty |= (level.is_some() && level != self.level) || dim != self.dim;
            self.level = level.or(self.level);
            self.dim = dim;
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut menu = vec![];
        if self.level.is_none() {
            menu.push(Item { name: "No display control".into(), info: "The gamepad service is not running".into(), icon: "screen".into(), ..Default::default() });
        }
        if let Some(level) = self.level {
            let info = format!("{level} of {LEVELS}, left and right change it");
            menu.push(Item { name: "Brightness".into(), info, icon: "screen".into(), setting: "brightness".into(), level: Some(level as f32 / LEVELS as f32), ..Default::default() });
            let mut choices = vec![];
            for (seconds, name) in DIMS {
                let info = if self.dim == seconds { "In use" } else { "" };
                choices.push(Item { name: name.into(), info: info.into(), icon: "clock".into(), setting: "dim".into(), key: seconds.into(), ..Default::default() });
            }
            let info = DIMS.iter().find(|d| d.0 == self.dim).map_or(format!("After {} seconds", self.dim), |d| if d.0 == "0" { d.1.into() } else { format!("After {} without input", d.1) });
            menu.push(Item { name: "Auto Dim".into(), info, icon: "moon".into(), setting: "dims".into(), items: choices, ..Default::default() });
        }
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "display") {
            item.items = menu.clone();
        }
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32) -> bool {
        let drawn = self.blank && self.off;
        self.blank = self.off;
        if self.off {
            gfx::quad(v, [-40.0, -40.0, vw + 80.0, 560.0], a.icons["solid"].0, [0.0, 0.0, 0.0, 1.0]);
        }
        drawn
    }
}
