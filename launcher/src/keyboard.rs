use crate::gfx;

pub const LETTERS: &[usize] = &[0, 1, 2];
pub const DIGITS: &[usize] = &[2, 0, 1];
pub const HEX: &[usize] = &[3];

const LAYOUTS: [(&str, &[&str]); 4] = [
    ("abc", &["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm_.@"]),
    ("#+=", &["1234567890", "!#$%&*()+=", "`~[]{}<>\\|", ";:'\",/?^"]),
    ("123", &["123", "456", "789", ".0/,"]),
    ("hex", &["0123", "4567", "89ab", "cdef"]),
];
const MAX: usize = 64;

#[derive(PartialEq)]
pub enum Outcome {
    Typing,
    Done,
    Cancelled,
}

pub struct Keyboard {
    pub title: String,
    pub text: String,
    secret: bool,
    show: bool,
    shift: bool,
    caps: bool,
    layout: usize,
    layouts: &'static [usize],
    row: usize,
    col: usize,
    fade: f32,
}

impl Keyboard {
    pub fn new(title: &str, text: &str, secret: bool, layouts: &'static [usize]) -> Keyboard {
        Keyboard { title: title.into(), text: text.into(), secret, show: false, shift: false, caps: false, layout: layouts[0], layouts, row: 0, col: 0, fade: 0.0 }
    }

    fn specials(&self) -> Vec<&'static str> {
        let at = self.layouts.iter().position(|&l| l == self.layout).unwrap_or(0);
        let next = self.layouts[(at + 1) % self.layouts.len()];
        let mut keys = vec![];
        if next != self.layout {
            keys.extend(["Shift", LAYOUTS[next].0, "Space"]);
        }
        keys.push("Delete");
        if self.secret {
            keys.push(if self.show { "Hide" } else { "Show" });
        }
        keys.extend(["Cancel", "Done"]);
        keys
    }

    pub fn key(&mut self, key: char) -> Outcome {
        let rows = LAYOUTS[self.layout].1;
        let keys = self.specials();
        let lens: Vec<usize> = rows.iter().map(|r| r.len()).chain([keys.len()]).collect();
        let (row, col, last) = (self.row, self.col, rows.len());
        if key == 'u' && row > 0 {
            self.row -= 1;
            self.col = (2 * col + 1) * lens[row - 1] / (2 * lens[row]);
        }
        if key == 'd' && row < last {
            self.row += 1;
            self.col = (2 * col + 1) * lens[row + 1] / (2 * lens[row]);
        }
        if key == 'l' && col > 0 {
            self.col -= 1;
        }
        if key == 'r' && col + 1 < lens[row] {
            self.col += 1;
        }
        let press = key == 'a';
        let mut label = if press && row == last { keys[col] } else { "" };
        let switch = if keys[0] == "Shift" { keys[1] } else { "" };
        let short = [('b', "Cancel"), ('x', "Delete"), ('y', "Space"), ('<', "Shift"), ('>', switch), ('s', "Done")];
        if let Some(s) = short.iter().find(|s| s.0 == key && keys.contains(&s.1)) {
            label = s.1;
        }
        let typed = rows.get(row).and_then(|r| r.chars().nth(col)).filter(|_| press);
        let typed = typed.map(|c| if self.shift != self.caps { c.to_ascii_uppercase() } else { c }).or((label == "Space").then_some(' '));
        if let Some(c) = typed.filter(|_| self.text.len() < MAX) {
            self.text.push(c);
            self.shift = false;
        }
        if label == "Shift" {
            let caps = self.shift;
            self.shift = !self.shift && !self.caps;
            self.caps = caps;
        }
        let switch = LAYOUTS.iter().position(|l| l.0 == label);
        if let Some(l) = switch {
            self.layout = l;
            self.col = LAYOUTS[l].1.get(self.row).map_or(self.col, |r| self.col.min(r.len() - 1));
        }
        if label == "Show" || label == "Hide" {
            self.show = !self.show;
        }
        if label == "Delete" {
            self.text.pop();
        }
        let mut outcome = Outcome::Typing;
        if label == "Done" {
            outcome = Outcome::Done;
        }
        if label == "Cancel" {
            outcome = Outcome::Cancelled;
        }
        outcome
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, time: f32, ease: f32) {
        self.fade += (1.0 - self.fade) * ease;
        let k = self.fade;
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha * k];
        let solid = a.icons["solid"].0;
        let cx = vw / 2.0;
        gfx::quad(v, [0.0, 0.0, vw, 480.0], solid, [0.0, 0.0, 0.0, 0.55 * k]);
        gfx::panel(v, a, [cx - 290.0, 62.0, 580.0, 408.0], 20.0, k);
        gfx::text(v, a, &self.title, cx, 96.0, 1, 1.0, white(0.85), 0.5);
        let masked = self.secret && !self.show;
        let shown: Vec<char> = self.text.chars().map(|c| if masked { '*' } else { c }).collect();
        let tail: String = shown[shown.len().saturating_sub(34)..].iter().collect();
        gfx::rounded(v, a, [cx - 260.0, 116.0, 520.0, 48.0], 10.0, white(0.12));
        let w = gfx::text(v, a, &tail, cx - 246.0, 140.0, 0, 0.72, white(1.0), 0.0);
        let blink = (time * 2.0) as i32 % 2 == 0;
        if blink {
            gfx::quad(v, [cx - 244.0 + w, 126.0, 2.0, 28.0], solid, white(0.9));
        }
        self.keys(v, a, cx, 200.0, 50.0, 1.0, k);
        let keys = self.specials();
        let all = [("square", "Delete"), ("triangle", "Space"), ("L", "Shift"), ("R", "Symbols"), ("Start", "Done"), ("circle", "Cancel")];
        let some = [all[0], all[4], all[5]];
        gfx::hints(v, a, if keys[0] == "Shift" { &all } else { &some }, cx, 448.0, k);
    }

    pub fn keys(&self, v: &mut Vec<f32>, a: &gfx::Atlas, cx: f32, top: f32, step: f32, stretch: f32, k: f32) {
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha * k];
        let rows = LAYOUTS[self.layout].1;
        let keys = self.specials();
        let longest = rows.iter().map(|r| r.len()).max().unwrap_or(1);
        for r in 0..=rows.len() {
            let special = r == rows.len();
            let mut labels: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
            if !special {
                labels = rows[r].chars().map(|c| if self.shift != self.caps { c.to_ascii_uppercase() } else { c }.to_string()).collect();
            }
            let kw = stretch * if special { 520.0 / labels.len() as f32 } else { (520.0 / longest as f32).min(104.0) };
            let x0 = cx - kw * labels.len() as f32 / 2.0;
            let y = top + r as f32 * step;
            for (i, l) in labels.iter().enumerate() {
                let lit = l == "Shift" && (self.shift || self.caps);
                let mut fill = white(if lit { 0.4 } else { 0.1 });
                if self.row == r && self.col == i {
                    fill = gfx::accent(a, k);
                }
                let l = if l == "Shift" && self.caps { "Caps" } else { l };
                gfx::rounded(v, a, [x0 + i as f32 * kw + 3.0, y - step * 0.42, kw - 6.0, step * 0.84], 8.0, fill);
                gfx::text(v, a, l, x0 + (i as f32 + 0.5) * kw, y, special as usize, if special { 0.95 } else { 0.62 }, white(1.0), 0.5);
            }
        }
    }
}
