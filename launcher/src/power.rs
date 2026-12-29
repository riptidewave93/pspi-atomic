use crate::{Item, gfx};

const ITEM: f32 = 150.0;
const HEIGHT: f32 = 56.0;
const MIDDLE: f32 = 406.0;

pub struct Power {
    items: Vec<Item>,
    pub row: Option<usize>,
    shown: f32,
    fade: f32,
}

impl Power {
    pub fn new(items: Vec<Item>) -> Power {
        Power { items, row: None, shown: 0.0, fade: 0.0 }
    }

    pub fn item(&self) -> Option<&Item> {
        self.row.and_then(|r| self.items.get(r))
    }

    pub fn key(&mut self, key: char) -> bool {
        let Some(row) = self.row else {
            let open = key == 'h' && !self.items.is_empty();
            if open {
                self.row = Some(0);
                self.shown = 0.0;
            }
            return open;
        };
        if key == 'l' || key == 'u' {
            self.row = Some(row.saturating_sub(1));
        }
        if key == 'r' || key == 'd' {
            self.row = Some((row + 1).min(self.items.len() - 1));
        }
        if key == 'a' {
            if let Some(cmd) = &self.items[row].command {
                let status = std::process::Command::new("sh").arg("-c").arg(cmd).status();
                if let Err(e) = status {
                    eprintln!("launch failed: {cmd}: {e}");
                }
            }
        }
        if key == 'a' || key == 'b' || key == 'h' {
            self.row = None;
        }
        true
    }

    pub fn tap(&mut self, at: (f32, f32), vw: f32) -> Option<char> {
        self.row?;
        let row = ((at.0 - vw / 2.0) / ITEM + self.items.len() as f32 / 2.0).floor();
        let hit = (at.1 - MIDDLE).abs() < HEIGHT / 2.0 && row >= 0.0 && row < self.items.len() as f32;
        if hit {
            self.row = Some(row as usize);
        }
        Some(if hit { 'a' } else { 'b' })
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, ease: f32) {
        self.fade += (if self.row.is_some() { 1.0 } else { 0.0 } - self.fade) * ease;
        self.shown += (self.row.map_or(self.shown, |r| r as f32) - self.shown) * ease;
        if self.fade < 0.01 {
            return;
        }
        let k = self.fade;
        let y = MIDDLE + (1.0 - k) * 12.0;
        let w = self.items.len() as f32 * ITEM + 12.0;
        let x = (vw - w) / 2.0;
        gfx::panel(v, a, [x, y - HEIGHT / 2.0, w, HEIGHT], HEIGHT / 2.0, k);
        gfx::rounded(v, a, [x + 6.0 + self.shown * ITEM, y - HEIGHT / 2.0 + 6.0, ITEM, HEIGHT - 12.0], HEIGHT / 2.0 - 6.0, gfx::accent(a, k));
        for (i, it) in self.items.iter().enumerate() {
            let label = gfx::text(&mut vec![], a, &it.name, 0.0, 0.0, 1, 1.0, [0.0; 4], 0.0);
            let left = x + 6.0 + (i as f32 + 0.5) * ITEM - (label + 32.0) / 2.0;
            let white = [1.0, 1.0, 1.0, k * if self.row == Some(i) { 1.0 } else { 0.7 }];
            gfx::icon(v, a, &it.icon, left + 12.0, y, 24.0, white, 0.0);
            gfx::text(v, a, &it.name, left + 32.0, y, 1, 1.0, white, 0.0);
        }
    }
}
