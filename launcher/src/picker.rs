use crate::{gfx, keyboard};

const STEP: u8 = 5;

pub struct Picker {
    pub rgb: [u8; 3],
    row: usize,
    entry: Option<keyboard::Keyboard>,
    fade: f32,
}

impl Picker {
    pub fn new(rgb: [u8; 3]) -> Picker {
        Picker { rgb, row: 0, entry: None, fade: 0.0 }
    }

    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.rgb[0], self.rgb[1], self.rgb[2])
    }

    pub fn key(&mut self, key: char) -> keyboard::Outcome {
        if let Some(k) = self.entry.as_mut() {
            let outcome = k.key(key);
            let text = k.text.trim_start_matches('#').to_string();
            let value = u32::from_str_radix(&text, 16).ok().filter(|_| text.len() == 6);
            let done = outcome == keyboard::Outcome::Done;
            if let Some(v) = value.filter(|_| done) {
                self.rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
            }
            if outcome == keyboard::Outcome::Cancelled || (done && value.is_some()) {
                self.entry = None;
            }
            return keyboard::Outcome::Typing;
        }
        let channel = self.row < 3;
        if key == 'u' && self.row > 0 {
            self.row -= 1;
        }
        if key == 'd' && self.row < 3 {
            self.row += 1;
        }
        if key == 'l' && channel {
            self.rgb[self.row] = self.rgb[self.row].saturating_sub(STEP);
        }
        if key == 'r' && channel {
            self.rgb[self.row] = self.rgb[self.row].saturating_add(STEP);
        }
        if key == 'a' && !channel {
            self.entry = Some(keyboard::Keyboard::new("Hex color, six digits", &self.hex()[1..], false, keyboard::HEX));
        }
        let mut outcome = keyboard::Outcome::Typing;
        if key == 'a' && channel {
            outcome = keyboard::Outcome::Done;
        }
        if key == 'b' {
            outcome = keyboard::Outcome::Cancelled;
        }
        outcome
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, time: f32, ease: f32) {
        self.fade += (1.0 - self.fade) * ease;
        let k = self.fade;
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha * k];
        let solid = a.icons["solid"].0;
        let pulse = 0.8 + 0.2 * (time * 2.2).sin();
        let x = vw - 400.0;
        gfx::panel(v, a, [x, 132.0, 370.0, 276.0], 20.0, k);
        gfx::text(v, a, "Custom color", x + 24.0, 160.0, 1, 1.0, white(0.85), 0.0);
        for (i, name) in ["Red", "Green", "Blue", "Hex"].iter().enumerate() {
            let y = 204.0 + i as f32 * 44.0;
            let on = self.row == i;
            if on {
                gfx::rounded(v, a, [x + 12.0, y - 20.0, 346.0, 40.0], 10.0, white(0.1 + 0.08 * pulse));
            }
            gfx::text(v, a, name, x + 24.0, y, 1, 0.95, white(if on { 1.0 } else { 0.6 }), 0.0);
            if i < 3 {
                let mut c = [0.0, 0.0, 0.0, k];
                c[i] = 1.0;
                gfx::quad(v, [x + 92.0, y - 4.0, 200.0, 8.0], solid, white(0.18));
                gfx::quad(v, [x + 92.0, y - 4.0, 200.0 * self.rgb[i] as f32 / 255.0, 8.0], solid, c);
                gfx::text(v, a, &self.rgb[i].to_string(), x + 344.0, y, 1, 0.95, white(0.85), 1.0);
            }
        }
        let c = self.rgb.map(|c| c as f32 / 255.0);
        gfx::text(v, a, &self.hex(), x + 92.0, 336.0, 1, 0.95, white(0.85), 0.0);
        gfx::text(v, a, "Type", x + 344.0, 336.0, 1, 0.9, white(0.5), 1.0);
        gfx::icon(v, a, "swatch", x + 330.0, 160.0, 30.0, [c[0], c[1], c[2], k], 0.0);
        gfx::hints(v, a, &[("cross", if self.row < 3 { "Keep" } else { "Type" }), ("circle", "Cancel")], x + 185.0, 384.0, k);
        if let Some(e) = self.entry.as_mut() {
            e.draw(v, a, vw, time, ease);
        }
    }
}
