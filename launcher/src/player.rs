use crate::keyboard::{Keyboard, LETTERS, Outcome};
use crate::library::{self, Library, Scan, Track};
use crate::music::Music;
use crate::gfx::{self, Atlas, Gfx, Picture};
use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

const TOP: f32 = 74.0;
const TALL: f32 = 346.0;
const ART: f32 = 300.0;
const LINES: usize = 5;

type Cover = (String, Option<image::RgbImage>);

#[derive(Clone, PartialEq)]
enum Source {
    Artists,
    Artist(String),
    Albums,
    Album(String, String),
    Songs,
    Folder(String),
    Search(String),
}

#[derive(Clone)]
enum Row {
    Artist(usize),
    Album(usize),
    Track(usize),
    Folder(String),
}

struct View {
    source: Source,
    rows: Vec<Row>,
    sel: usize,
    pos: f32,
}

pub struct Player {
    lib: Library,
    root: String,
    loaded: bool,
    scan: Option<Scan>,
    views: Vec<View>,
    pub playing: bool,
    keyboard: Option<Keyboard>,
    menu: Option<(Vec<&'static str>, usize)>,
    sel: usize,
    pos: f32,
    seen: String,
    streak: (char, usize, Option<Instant>),
    letter: Option<Instant>,
    covers: HashMap<String, Option<glow::Texture>>,
    art: Option<(String, Option<(glow::Texture, [f32; 3])>)>,
    loading: Option<std::thread::JoinHandle<()>>,
    tx: Sender<Cover>,
    rx: Receiver<Cover>,
}

fn clock(t: f32) -> String {
    format!("{}:{:02}", t as u32 / 60, t as u32 % 60)
}

fn long(t: &Track) -> String {
    if t.length > 0 { clock(t.length as f32) } else { String::new() }
}

fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

fn tint(img: &image::RgbImage) -> [f32; 3] {
    let mut sum = [0.0f32; 4];
    for p in img.pixels().step_by(7) {
        let c = p.0.map(|v| v as f32 / 255.0);
        let weight = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) + 0.02;
        for i in 0..3 {
            sum[i] += c[i] * weight;
        }
        sum[3] += weight;
    }
    let c = [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]];
    let scale = 0.62 / c[0].max(c[1]).max(c[2]).max(0.05);
    c.map(|v| v * scale)
}

impl Player {
    pub fn new() -> Player {
        let (tx, rx) = channel();
        let root = format!("{}/var/mnt/data/music", std::env::var("PSPI_ROOT").unwrap_or_default());
        Player {
            lib: Library::default(),
            root,
            loaded: false,
            scan: None,
            views: vec![],
            playing: false,
            keyboard: None,
            menu: None,
            sel: 0,
            pos: 0.0,
            seen: String::new(),
            streak: ('.', 0, None),
            letter: None,
            covers: HashMap::new(),
            art: None,
            loading: None,
            tx,
            rx,
        }
    }

    pub fn active(&self) -> bool {
        self.playing || !self.views.is_empty()
    }

    pub fn typing(&self) -> bool {
        self.keyboard.is_some()
    }

    pub fn refresh(&mut self) {
        if self.scan.is_none() {
            let _ = std::fs::create_dir(&self.root);
            self.scan = Some(Scan::new(self.root.clone(), !self.loaded));
        }
    }

    pub fn release(&mut self) {
        if let Some(scan) = self.scan.take() {
            let _ = scan.cancel().join();
        }
        if let Some(cover) = self.loading.take() {
            let _ = cover.join();
        }
    }

    pub fn tint(&self) -> Option<[f32; 3]> {
        self.art.as_ref().filter(|_| self.playing).and_then(|a| a.1).map(|a| a.1)
    }

    fn rows(&self, source: &Source) -> Vec<Row> {
        let lib = &self.lib;
        match source {
            Source::Artists => (0..lib.artists.len()).map(Row::Artist).collect(),
            Source::Artist(name) => lib.artists.iter().find(|a| a.0 == *name).map_or(vec![], |a| a.1.iter().map(|&i| Row::Album(i)).collect()),
            Source::Albums => (0..lib.albums.len()).map(Row::Album).collect(),
            Source::Album(name, artist) => lib.albums.iter().find(|a| a.name == *name && a.artist == *artist).map_or(vec![], |a| a.tracks.iter().map(|&i| Row::Track(i)).collect()),
            Source::Songs => (0..lib.tracks.len()).map(Row::Track).collect(),
            Source::Search(text) => lib.search(text).into_iter().map(Row::Track).collect(),
            Source::Folder(path) => {
                let mut folders = BTreeSet::new();
                let mut files = vec![];
                for (i, t) in lib.tracks.iter().enumerate() {
                    let Some(rest) = t.path.strip_prefix(path.as_str()).and_then(|r| r.strip_prefix('/')) else { continue };
                    match rest.split_once('/') {
                        Some((folder, _)) => drop(folders.insert(folder.to_string())),
                        None => files.push(i),
                    }
                }
                files.sort_by_key(|&i| &lib.tracks[i].path);
                folders.into_iter().map(|f| Row::Folder(format!("{path}/{f}"))).chain(files.into_iter().map(Row::Track)).collect()
            }
        }
    }

    fn push(&mut self, source: Source) {
        let rows = self.rows(&source);
        self.views.push(View { source, rows, sel: 0, pos: 0.0 });
    }

    pub fn open(&mut self, setting: &str, music: &Music) -> bool {
        let source = match setting {
            "artists" => Some(Source::Artists),
            "albums" => Some(Source::Albums),
            "songs" => Some(Source::Songs),
            "folders" => Some(Source::Folder(self.root.clone())),
            "search" => Some(Source::Search(String::new())),
            _ => None,
        };
        if setting == "search" {
            self.keyboard = Some(Keyboard::new("", "", false, LETTERS));
        }
        if setting == "playing" && music.track().is_some() {
            self.show(music);
        }
        let opened = source.is_some();
        if let Some(s) = source {
            self.push(s);
        }
        opened || setting == "playing"
    }

    fn show(&mut self, music: &Music) {
        self.playing = true;
        self.sel = music.at;
        self.pos = music.at as f32;
    }

    fn tracks(&self, row: &Row) -> Vec<usize> {
        match row {
            Row::Track(i) => vec![*i],
            Row::Album(i) => self.lib.albums[*i].tracks.clone(),
            Row::Artist(i) => self.lib.artists[*i].1.iter().flat_map(|&a| self.lib.albums[a].tracks.clone()).collect(),
            Row::Folder(path) => {
                let inside = format!("{path}/");
                let mut list: Vec<usize> = (0..self.lib.tracks.len()).filter(|&i| self.lib.tracks[i].path.starts_with(&inside)).collect();
                list.sort_by_key(|&i| &self.lib.tracks[i].path);
                list
            }
        }
    }

    fn take(&self, list: &[usize]) -> Vec<Track> {
        list.iter().map(|&i| self.lib.tracks[i].clone()).collect()
    }

    fn play(&mut self, music: &mut Music, shuffle: bool) {
        let Some(view) = self.views.last() else { return };
        let Some(row) = view.rows.get(view.sel) else { return };
        let first = self.tracks(row)[0];
        let whole = |rows: &[Row]| rows.iter().flat_map(|r| self.tracks(r)).collect::<Vec<usize>>();
        let songs: Vec<Row> = view.rows.iter().filter(|r| shuffle || matches!(r, Row::Track(_))).cloned().collect();
        let mut list = whole(&songs);
        if matches!(view.source, Source::Search(_)) {
            list = self.lib.albums.iter().find(|a| a.tracks.contains(&first)).map_or(list, |a| a.tracks.clone());
        }
        let at = list.iter().position(|&i| i == first).unwrap_or(0);
        let tracks = self.take(&list);
        music.shuffle |= shuffle;
        music.play(tracks, at);
        self.show(music);
    }

    fn initial(&self, row: &Row) -> char {
        let name = match row {
            Row::Artist(i) => &self.lib.artists[*i].0,
            Row::Album(i) => &self.lib.albums[*i].name,
            Row::Track(i) => &self.lib.tracks[*i].title,
            Row::Folder(_) => return '#',
        };
        library::plain(name).chars().next().filter(|c| c.is_alphabetic()).map_or('#', |c| c.to_ascii_uppercase())
    }

    fn step(&mut self, down: bool) {
        let key = if down { 'd' } else { 'u' };
        let held = self.streak.0 == key && self.streak.2.is_some_and(|t| t.elapsed().as_millis() < 160);
        self.streak = (key, if held { self.streak.1 + 1 } else { 0 }, Some(Instant::now()));
        let Some(view) = self.views.last() else { return };
        let sorted = matches!(view.source, Source::Artists | Source::Albums | Source::Songs) && view.rows.len() > 30;
        let fast = sorted && self.streak.1 > 10;
        let last = view.rows.len().saturating_sub(1);
        let mut to = if down { (view.sel + 1).min(last) } else { view.sel.saturating_sub(1) };
        if fast {
            let from = self.initial(&view.rows[view.sel]);
            let other = |i: &usize| self.initial(&view.rows[*i]) != from;
            to = if down { (view.sel..=last).find(other).unwrap_or(last) } else { (0..view.sel).rev().find(other).unwrap_or(0) };
            if self.streak.1 % 3 > 0 {
                to = view.sel;
            }
            self.letter = Some(Instant::now());
        }
        if let Some(v) = self.views.last_mut() {
            v.sel = to;
        }
    }

    fn act(&mut self, action: &str, music: &mut Music) {
        if action.starts_with("Repeat") {
            music.set_repeat();
        }
        if action.starts_with("Shuffle") {
            music.set_shuffle(!music.shuffle);
            self.sel = music.at;
        }
        if action == "Remove" {
            music.remove(self.sel);
            self.sel = self.sel.min(music.queue.len().saturating_sub(1));
        }
        let next = action == "Play Next";
        if next || action == "Add to Queue" {
            let row = self.views.last().and_then(|v| v.rows.get(v.sel).cloned());
            let list = row.map_or(vec![], |r| self.tracks(&r));
            music.add(self.take(&list), next);
        }
    }

    fn typed(&mut self, key: char) -> bool {
        let Some(board) = self.keyboard.as_mut() else { return false };
        let before = board.text.clone();
        let outcome = board.key(key);
        let text = board.text.clone();
        if outcome == Outcome::Cancelled {
            self.keyboard = None;
            self.views.pop();
            return true;
        }
        if outcome == Outcome::Done {
            self.keyboard = None;
        }
        if text != before {
            let source = Source::Search(text);
            let rows = self.rows(&source);
            self.views.pop();
            self.views.push(View { source, rows, sel: 0, pos: 0.0 });
        }
        true
    }

    fn tap(&mut self, at: (f32, f32), vw: f32, music: &mut Music) -> Vec<char> {
        let (x, y) = at;
        if y < 64.0 {
            return vec!['b'];
        }
        if self.playing {
            let length = music.track().map_or(0, |t| t.length) as f32;
            if y > 380.0 && y < 425.0 {
                music.seek(((x - 36.0) / (vw - 72.0)).clamp(0.0, 1.0) * length);
            }
            if y < 380.0 && x < 36.0 + ART {
                music.toggle();
            }
            if y > 425.0 && (x - 376.0).abs() < 24.0 {
                return vec!['y'];
            }
            if y > 425.0 && (x - 424.0).abs() < 24.0 {
                music.set_repeat();
            }
            let row = ((y - 196.0) / 36.0).round() + self.first(self.pos, music.queue.len());
            let hit = x > 350.0 && (178.0..376.0).contains(&y) && row >= 0.0 && (row as usize) < music.queue.len();
            if hit {
                self.sel = row as usize;
                return vec!['a'];
            }
            return vec![];
        }
        let Some(view) = self.views.last_mut() else { return vec![] };
        let (pitch, shown) = shape(view);
        let row = ((y - TOP) / pitch - 0.5 + top(view.pos, view.rows.len(), shown)).round() as usize;
        let hit = (TOP..TOP + TALL).contains(&y) && row < view.rows.len();
        if hit {
            view.sel = row;
        }
        if hit { vec!['a'] } else { vec![] }
    }

    fn first(&self, pos: f32, len: usize) -> f32 {
        top(pos, len, LINES)
    }

    pub fn key(&mut self, key: char, tapped: (f32, f32), vw: f32, later: &mut Vec<char>, music: &mut Music) -> bool {
        if !self.active() {
            return false;
        }
        if let Some((list, at)) = self.menu.as_mut() {
            if key == 'u' {
                *at = at.saturating_sub(1);
            }
            if key == 'd' {
                *at = (*at + 1).min(list.len() - 1);
            }
            let action = list[*at];
            if key == 'a' {
                self.act(action, music);
            }
            if "abxt".contains(key) {
                self.menu = None;
            }
            return true;
        }
        if !self.playing && self.typed(key) {
            return true;
        }
        if key == 't' {
            later.extend(self.tap(tapped, vw, music));
            return true;
        }
        music.key(key);
        if self.playing {
            if key == 'u' {
                self.sel = self.sel.saturating_sub(1);
            }
            if key == 'd' {
                self.sel = (self.sel + 1).min(music.queue.len().saturating_sub(1));
            }
            if key == 'l' || key == 'r' {
                music.seek(music.time() + if key == 'l' { -10.0 } else { 10.0 });
            }
            if key == 'a' && self.sel == music.at {
                music.toggle();
            }
            if key == 'a' && self.sel != music.at {
                music.jump(self.sel);
            }
            if key == 'y' {
                self.act("Shuffle", music);
            }
            if key == 'x' {
                let repeat = ["Repeat All", "Repeat One", "Repeat Off"][music.repeat];
                let mut list = vec![repeat, if music.shuffle { "Shuffle Off" } else { "Shuffle On" }];
                if self.sel != music.at {
                    list.push("Remove");
                }
                self.menu = Some((list, 0));
            }
            if key == 'b' {
                self.playing = false;
            }
            return true;
        }
        if key == 'u' || key == 'd' {
            self.step(key == 'd');
        }
        let Some(view) = self.views.last() else { return true };
        let row = view.rows.get(view.sel).cloned();
        if key == 'b' || key == 'l' {
            let text = if let Source::Search(t) = &view.source { Some(t.clone()) } else { None };
            if text.is_some() {
                self.keyboard = text.map(|t| Keyboard::new("", &t, false, LETTERS));
            } else {
                self.views.pop();
            }
            return true;
        }
        let Some(row) = row else { return true };
        if key == 'x' {
            self.menu = Some((vec!["Play Next", "Add to Queue"], 0));
        }
        if key == 'y' {
            self.play(music, true);
        }
        if key == 'a' || key == 'r' {
            match row {
                Row::Artist(i) => self.push(Source::Artist(self.lib.artists[i].0.clone())),
                Row::Album(i) => self.push(Source::Album(self.lib.albums[i].name.clone(), self.lib.albums[i].artist.clone())),
                Row::Folder(path) => self.push(Source::Folder(path)),
                Row::Track(_) if key == 'a' => self.play(music, false),
                Row::Track(_) => {}
            }
        }
        true
    }

    pub fn update(&mut self, gfx: &Gfx, music: &Music) {
        while let Some(lib) = self.scan.as_ref().and_then(|s| s.found.try_recv().ok()) {
            self.lib = lib;
            self.loaded = true;
            let views: Vec<View> = std::mem::take(&mut self.views);
            for v in views {
                let rows = self.rows(&v.source);
                self.views.push(View { sel: v.sel.min(rows.len().saturating_sub(1)), rows, ..v });
            }
        }
        if self.scan.as_ref().is_some_and(|s| s.done()) {
            self.scan = None;
        }
        let now = music.track().map(|t| t.path.clone()).unwrap_or_default();
        if now != self.seen {
            self.seen = now.clone();
            self.sel = music.at;
        }
        if let Ok((path, img)) = self.rx.try_recv() {
            self.loading = None;
            let big = img.as_ref().is_none_or(|i| i.width() > 100);
            let old = if big { self.art.take().and_then(|a| a.1).map(|a| a.0) } else { None };
            if let Some(t) = old {
                unsafe { glow::HasContext::delete_texture(&gfx.gl, t) };
            }
            let made = img.as_ref().map(|i| (gfx.texture(i), tint(i)));
            if let Some(name) = path.strip_prefix("small ") {
                self.covers.insert(name.to_string(), made.map(|m| m.0));
            } else {
                self.art = Some((path, made));
            }
        }
        if self.loading.is_some() || !self.active() {
            return;
        }
        let mut want = None;
        if self.playing && self.art.as_ref().is_none_or(|a| a.0 != now) {
            want = Some((now.clone(), now, 600));
        }
        let calm = self.streak.2.is_none_or(|t| t.elapsed().as_millis() > 200);
        if let Some(view) = self.views.last().filter(|_| !self.playing && calm) {
            let (_, shown) = shape(view);
            let from = top(view.pos, view.rows.len(), shown) as usize;
            let albums = view.rows.iter().skip(from).take(shown + 1).filter_map(|r| if let Row::Album(i) = r { Some(*i) } else { None });
            let missing = albums.map(|i| &self.lib.tracks[self.lib.albums[i].tracks[0]].path).find(|p| !self.covers.contains_key(*p));
            want = missing.map(|p| (format!("small {p}"), p.clone(), 88));
        }
        if self.covers.len() > 300 {
            for t in self.covers.drain().filter_map(|c| c.1) {
                unsafe { glow::HasContext::delete_texture(&gfx.gl, t) };
            }
        }
        if let Some((name, path, size)) = want {
            let tx = self.tx.clone();
            self.loading = Some(std::thread::spawn(move || {
                let img = std::panic::catch_unwind(|| library::cover(&path, size)).ok().flatten();
                let _ = tx.send((name, img));
            }));
        }
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, pics: &mut Vec<Picture>, a: &Atlas, vw: f32, ease: f32, time: f32, music: &Music) {
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
        if self.playing {
            self.pos += (self.sel as f32 - self.pos) * ease;
            self.now(v, pics, a, vw, music);
        }
        if let Some(view) = self.views.last_mut().filter(|_| !self.playing) {
            view.pos += (view.sel as f32 - view.pos) * ease;
        }
        if let Some(view) = self.views.last().filter(|_| !self.playing) {
            let title = match &view.source {
                Source::Artists => "Artists".to_string(),
                Source::Albums => "Albums".into(),
                Source::Songs => "Songs".into(),
                Source::Search(_) => "Search".into(),
                Source::Artist(name) | Source::Album(name, _) => name.clone(),
                Source::Folder(path) => path.strip_prefix(&self.root).filter(|p| !p.is_empty()).map_or("Folders".into(), |p| p[1..].replace('/', "  /  ")),
            };
            gfx::text(v, a, &gfx::fit(a, &format!("Music  /  {title}"), 1, 0.95, vw - 60.0), 22.0, 52.0, 1, 0.95, white(0.8), 0.0);
            if self.keyboard.is_some() {
                self.search(v, a, vw, time, view);
            } else {
                self.list(v, pics, a, vw, view, music);
            }
        }
        if let Some((list, at)) = &self.menu {
            let h = list.len() as f32 * 44.0 + 16.0;
            let (x, y) = (vw / 2.0 - 120.0, 240.0 - h / 2.0);
            gfx::panel(v, a, [x, y, 240.0, h], 22.0, 1.0);
            for (i, label) in list.iter().enumerate() {
                let cy = y + 30.0 + i as f32 * 44.0;
                if i == *at {
                    gfx::rounded(v, a, [x + 8.0, cy - 20.0, 224.0, 40.0], 16.0, gfx::accent(a, 1.0));
                }
                gfx::text(v, a, label, vw / 2.0, cy, 1, 1.0, white(0.95), 0.5);
            }
        }
    }

    fn list(&self, v: &mut Vec<f32>, pics: &mut Vec<Picture>, a: &Atlas, vw: f32, view: &View, music: &Music) {
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
        gfx::panel(v, a, [22.0, TOP, vw - 44.0, TALL], 18.0, 0.88);
        if view.rows.is_empty() {
            let note = if self.scan.is_some() { "Looking for music…" } else { "Nothing here yet" };
            gfx::text(v, a, note, vw / 2.0, TOP + TALL / 2.0, 1, 1.0, white(0.7), 0.5);
            return;
        }
        let (pitch, shown) = shape(view);
        let first = top(view.pos, view.rows.len(), shown);
        let now = music.track().map(|t| t.path.as_str());
        for (i, row) in view.rows.iter().enumerate().skip(first as usize).take(shown + 2) {
            let y = TOP + (i as f32 - first + 0.5) * pitch;
            let inside = ((y - TOP) / pitch).min((TOP + TALL - y) / pitch) * 2.0;
            let k = inside.clamp(0.0, 1.0).powi(2);
            if k < 0.05 {
                continue;
            }
            if i == view.sel {
                gfx::rounded(v, a, [28.0, y - pitch / 2.0 + 1.0, vw - 56.0, pitch - 2.0], 12.0, gfx::accent(a, k));
            }
            let mut line = |name: &str, under: &str, side: &str, end: &str| {
                let lift = if under.is_empty() { 0.0 } else { 9.0 };
                let x = if lift > 0.0 { 94.0 } else { 70.0 };
                let room = if side.is_empty() { vw - x - 110.0 } else { vw * 0.525 - x - 16.0 };
                gfx::text(v, a, &gfx::fit(a, name, 1, 1.05, room), x, y - lift, 1, 1.05, white(0.95 * k), 0.0);
                gfx::text(v, a, &gfx::fit(a, under, 1, 0.8, room), x, y + 12.0, 1, 0.8, white(0.7 * k), 0.0);
                gfx::text(v, a, &gfx::fit(a, side, 1, 0.9, vw * 0.36), vw * 0.525, y, 1, 0.9, white(0.65 * k), 0.0);
                gfx::text(v, a, end, vw - 44.0, y, 1, 0.85, white(0.6 * k), 1.0);
            };
            match row {
                Row::Artist(n) => {
                    let (name, albums) = &self.lib.artists[*n];
                    line(name, "", "", &count(albums.len(), "album"));
                    gfx::icon(v, a, "note", 48.0, y, 20.0, white(0.7 * k), 0.0);
                }
                Row::Folder(path) => {
                    line(path.rsplit('/').next().unwrap_or(path), "", "", "");
                    gfx::icon(v, a, "folder", 48.0, y, 22.0, white(0.7 * k), 0.0);
                }
                Row::Track(n) => {
                    let t = &self.lib.tracks[*n];
                    line(&t.title, "", &t.artist, &long(t));
                    if now == Some(t.path.as_str()) {
                        gfx::icon(v, a, if music.playing() { "play" } else { "pause" }, 48.0, y, 16.0, white(0.95 * k), 0.0);
                    }
                }
                Row::Album(n) => {
                    let album = &self.lib.albums[*n];
                    line(&album.name, &album.artist, "", &album.year);
                    let cover = self.covers.get(&self.lib.tracks[album.tracks[0]].path).copied().flatten();
                    if let Some(tex) = cover {
                        gfx::picture(v, pics, tex, 36.0, y - 22.0, 44.0, 6.0, k);
                    } else {
                        gfx::rounded(v, a, [36.0, y - 22.0, 44.0, 44.0], 6.0, white(0.1 * k));
                        gfx::icon(v, a, "note", 58.0, y, 24.0, white(0.6 * k), 0.0);
                    }
                }
            }
        }
        if self.letter.is_some_and(|t| t.elapsed().as_millis() < 700) {
            gfx::panel(v, a, [vw / 2.0 - 45.0, 200.0, 90.0, 90.0], 22.0, 1.0);
            gfx::text(v, a, &self.initial(&view.rows[view.sel]).to_string(), vw / 2.0, 245.0, 0, 1.4, white(1.0), 0.5);
        }
    }

    fn search(&self, v: &mut Vec<f32>, a: &Atlas, vw: f32, time: f32, view: &View) {
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
        let Some(board) = &self.keyboard else { return };
        gfx::panel(v, a, [22.0, TOP, vw - 44.0, 40.0], 12.0, 0.95);
        let w = gfx::text(v, a, &board.text, 42.0, 94.0, 1, 1.15, white(1.0), 0.0);
        let blink = (time * 2.0) as i32 % 2 == 0;
        if blink {
            gfx::quad(v, [44.0 + w, 82.0, 2.0, 24.0], a.icons["solid"].0, white(0.9));
        }
        if !board.text.is_empty() {
            gfx::text(v, a, &format!("{} found", view.rows.len()), vw - 42.0, 94.0, 1, 0.85, white(0.6), 1.0);
        }
        for (i, row) in view.rows.iter().take(3).enumerate() {
            let y = 138.0 + i as f32 * 36.0;
            if let Row::Track(n) = row {
                let t = &self.lib.tracks[*n];
                gfx::icon(v, a, "note", 48.0, y, 18.0, white(0.7), 0.0);
                gfx::text(v, a, &gfx::fit(a, &t.title, 1, 1.0, vw * 0.42), 70.0, y, 1, 1.0, white(0.95), 0.0);
                gfx::text(v, a, &gfx::fit(a, &t.artist, 1, 0.9, vw * 0.36), vw * 0.525, y, 1, 0.9, white(0.65), 0.0);
            }
        }
        gfx::quad(v, [0.0, 254.0, vw, 226.0], a.icons["solid"].0, [0.055, 0.063, 0.082, 0.93]);
        board.keys(v, a, vw / 2.0, 282.0, 42.0, 1.32, 1.0);
    }

    fn now(&self, v: &mut Vec<f32>, pics: &mut Vec<Picture>, a: &Atlas, vw: f32, music: &Music) {
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
        let Some(track) = music.track() else { return };
        gfx::quad(v, [0.0, 0.0, vw, 480.0], a.icons["solid"].0, [0.0, 0.0, 0.0, 0.35]);
        let art = self.art.as_ref().filter(|x| x.0 == track.path);
        if let Some((tex, _)) = art.and_then(|x| x.1) {
            gfx::picture(v, pics, tex, 36.0, 64.0, ART, 14.0, 1.0);
        } else {
            gfx::rounded(v, a, [36.0, 64.0, ART, ART], 14.0, white(0.08));
            gfx::icon(v, a, "note", 36.0 + ART / 2.0, 64.0 + ART / 2.0, 110.0, white(0.35), 0.0);
        }
        let room = vw - 366.0 - 30.0;
        gfx::text(v, a, &gfx::fit(a, &track.title, 0, 0.92, room), 366.0, 88.0, 0, 0.92, white(1.0), 0.0);
        gfx::text(v, a, &gfx::fit(a, &track.artist, 1, 1.05, room), 366.0, 122.0, 1, 1.05, white(0.8), 0.0);
        gfx::text(v, a, &gfx::fit(a, &track.album, 1, 0.9, room), 366.0, 148.0, 1, 0.9, white(0.6), 0.0);
        let first = self.first(self.pos, music.queue.len());
        for (i, t) in music.queue.iter().enumerate().skip(first as usize).take(LINES + 1) {
            let y = 196.0 + (i as f32 - first) * 36.0;
            let k = ((y - 172.0) / 24.0).min((364.0 - y) / 24.0).clamp(0.0, 1.0);
            if i == self.sel {
                gfx::rounded(v, a, [360.0, y - 17.0, vw - 390.0, 34.0], 9.0, gfx::accent(a, k));
            }
            if i == music.at {
                gfx::icon(v, a, if music.playing() { "play" } else { "pause" }, 379.0, y, 14.0, white(k), 0.0);
            } else {
                gfx::text(v, a, &(i + 1).to_string(), 379.0, y, 1, 0.75, white(0.5 * k), 0.5);
            }
            gfx::text(v, a, &gfx::fit(a, &t.title, 1, 0.95, room - 100.0), 400.0, y, 1, 0.95, white(if i == music.at { 1.0 } else { 0.75 } * k), 0.0);
            gfx::text(v, a, &long(t), vw - 44.0, y, 1, 0.75, white(0.6 * k), 1.0);
        }
        let time = music.time();
        let part = (time / track.length.max(1) as f32).min(1.0);
        let wide = vw - 72.0;
        gfx::rounded(v, a, [36.0, 401.5, wide, 5.0], 2.5, white(0.22));
        gfx::rounded(v, a, [36.0, 401.5, (wide * part).max(5.0), 5.0], 2.5, white(0.95));
        gfx::rounded(v, a, [36.0 + wide * part - 7.0, 397.0, 14.0, 14.0], 7.0, white(1.0));
        gfx::text(v, a, &clock(time), 36.0, 434.0, 1, 0.85, white(0.8), 0.0);
        gfx::text(v, a, &long(track), vw - 36.0, 434.0, 1, 0.85, white(0.8), 1.0);
        gfx::icon(v, a, "shuffle", 376.0, 436.0, 22.0, white(if music.shuffle { 1.0 } else { 0.35 }), 0.0);
        gfx::icon(v, a, "repeat", 424.0, 436.0, 22.0, white(if music.repeat > 0 { 1.0 } else { 0.35 }), 0.0);
        if music.repeat == 2 {
            gfx::text(v, a, "1", 440.0, 429.0, 1, 0.7, white(1.0), 0.0);
        }
    }
}

fn shape(view: &View) -> (f32, usize) {
    let covers = matches!(view.rows.first(), Some(Row::Album(_)));
    let shown = if covers { 6 } else { 8 };
    (TALL / shown as f32, shown)
}

fn top(pos: f32, len: usize, shown: usize) -> f32 {
    (pos - (shown / 2) as f32).clamp(0.0, len.saturating_sub(shown) as f32)
}
