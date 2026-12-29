use crate::library::{self, Track};
use crate::gfx;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

#[derive(Default)]
pub struct Music {
    mpv: Option<(Child, UnixStream)>,
    pub queue: Vec<Track>,
    order: Vec<Track>,
    pub at: usize,
    pub shuffle: bool,
    pub repeat: usize,
    paused: bool,
    anchor: f32,
    since: Option<Instant>,
    resume: Option<f32>,
    loaded: bool,
    waiting: usize,
    buffer: String,
}

impl Music {
    pub fn new() -> Music {
        let position = std::fs::read_to_string(library::file("position")).unwrap_or_default();
        let f: Vec<f32> = position.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        let get = |i: usize| f.get(i).copied().unwrap_or(0.0);
        let queue = library::load("queue");
        let at = (get(0) as usize).min(queue.len().saturating_sub(1));
        Music { order: library::load("order"), queue, at, anchor: get(1), shuffle: get(2) > 0.0, repeat: get(3) as usize % 3, paused: true, ..Default::default() }
    }

    fn request(&mut self, command: &str, id: u32) {
        if let Some((_, socket)) = &mut self.mpv {
            let _ = writeln!(socket, "{{\"command\":[{command}],\"request_id\":{id}}}");
        }
    }

    fn send(&mut self, command: &str) {
        self.request(command, 0);
    }

    fn save(&self, lists: bool) {
        let position = format!("{} {} {} {}\n", self.at, self.time(), self.shuffle as u8, self.repeat);
        let mut done = library::write("position", &position);
        if lists {
            done = done.and(library::save("queue", &self.queue)).and(library::save("order", &self.order));
        }
        if let Err(e) = done {
            eprintln!("cannot save the music queue: {e}");
        }
    }

    pub fn time(&self) -> f32 {
        let length = self.track().map_or(0, |t| t.length);
        let end = if length > 0 { length as f32 } else { f32::MAX };
        (self.anchor + self.since.map_or(0.0, |s| s.elapsed().as_secs_f32())).min(end)
    }

    fn mark(&mut self, time: f32) {
        self.anchor = time.max(0.0);
        self.since = (self.mpv.is_some() && !self.paused).then(Instant::now);
    }

    pub fn track(&self) -> Option<&Track> {
        self.queue.get(self.at)
    }

    pub fn playing(&self) -> bool {
        self.mpv.is_some() && !self.paused
    }

    pub fn stop(&mut self) {
        if let Some((mut child, socket)) = self.mpv.take() {
            self.anchor = self.time();
            self.since = None;
            self.paused = true;
            self.save(false);
            drop(socket);
            let _ = child.wait();
        }
    }

    fn start(&mut self) -> std::io::Result<()> {
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let child = Command::new("mpv")
            .args(["--no-config", "--no-video", "--no-terminal", "--load-scripts=no", "--ytdl=no", "--idle=yes", "--prefetch-playlist=yes", "--replaygain=album", "--input-ipc-client=fd://0"])
            .stdin(Stdio::from(std::os::fd::OwnedFd::from(theirs)))
            .spawn()?;
        self.mpv = Some((child, ours));
        self.buffer.clear();
        self.waiting = 0;
        self.send("\"observe_property\",1,\"playlist-pos\"");
        self.send("\"observe_property\",2,\"pause\"");
        self.loops();
        Ok(())
    }

    fn loops(&mut self) {
        for (name, on) in [("loop-playlist", self.repeat == 1), ("loop-file", self.repeat == 2)] {
            self.send(&format!("\"set_property\",\"{name}\",\"{}\"", if on { "inf" } else { "no" }));
        }
    }

    fn list(&mut self, skip: Option<usize>) {
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into());
        let file = format!("{dir}/pspi-music.m3u");
        let text: String = self.queue.iter().enumerate().filter(|(i, _)| Some(*i) != skip).map(|(_, t)| format!("{}\n", t.path)).collect();
        if let Err(e) = std::fs::write(&file, text) {
            eprintln!("cannot write {file}: {e}");
        }
        self.send(&format!("\"loadlist\",\"{file}\",\"append\""));
    }

    fn settle(&mut self) {
        self.waiting += 1;
        self.request("\"get_property\",\"playlist-pos\"", 6);
    }

    fn load(&mut self, from: f32) {
        if self.queue.is_empty() {
            return;
        }
        if self.mpv.is_none() {
            if let Err(e) = self.start() {
                eprintln!("cannot play music: {e}");
                return;
            }
        }
        let resume = from > 1.0;
        self.resume = resume.then_some(from);
        self.loaded = false;
        self.send("\"stop\"");
        self.send(&format!("\"set_property\",\"pause\",{resume}"));
        self.list(None);
        self.send(&format!("\"playlist-play-index\",{}", self.at));
        self.settle();
        self.paused = false;
        self.mark(from);
    }

    fn edited(&mut self) {
        if self.mpv.is_some() {
            self.send("\"playlist-clear\"");
            self.list(Some(self.at));
            self.send(&format!("\"playlist-move\",0,{}", self.at + 1));
            self.settle();
        }
        self.save(true);
    }

    fn mix(&mut self) {
        let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        self.queue.swap(0, self.at);
        self.at = 0;
        for i in (2..self.queue.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.queue.swap(i, 1 + (seed >> 33) as usize % i);
        }
    }

    pub fn play(&mut self, tracks: Vec<Track>, at: usize) {
        self.order = tracks.clone();
        self.queue = tracks;
        self.at = at;
        if self.shuffle && !self.queue.is_empty() {
            self.mix();
        }
        self.load(0.0);
        self.save(true);
    }

    pub fn toggle(&mut self) {
        if self.mpv.is_none() {
            self.load(self.time());
        } else {
            self.send("\"cycle\",\"pause\"");
        }
    }

    pub fn jump(&mut self, to: usize) {
        self.at = to;
        self.load(0.0);
        self.save(false);
    }

    pub fn seek(&mut self, to: f32) {
        self.mark(to);
        if self.mpv.is_some() && !self.loaded {
            self.resume = Some(to);
            return;
        }
        self.send(&format!("\"seek\",{},\"absolute\"", to.max(0.0)));
    }

    pub fn skip(&mut self, forward: bool) {
        let last = self.at + 1 >= self.queue.len();
        if !forward && (self.time() > 3.0 || self.at == 0) {
            self.seek(0.0);
            return;
        }
        if forward && last && self.repeat != 1 {
            return;
        }
        let to = if forward { (self.at + 1) % self.queue.len().max(1) } else { self.at - 1 };
        self.at = to;
        self.mark(0.0);
        if self.mpv.is_some() {
            self.send(&format!("\"playlist-play-index\",{to}"));
            self.settle();
        }
        self.save(false);
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        let current = self.track().map(|t| t.path.clone());
        if on && current.is_some() {
            self.mix();
        }
        if !on {
            self.queue = self.order.clone();
            self.at = self.queue.iter().position(|t| Some(&t.path) == current.as_ref()).unwrap_or(0);
        }
        self.edited();
    }

    pub fn set_repeat(&mut self) {
        self.repeat = (self.repeat + 1) % 3;
        self.loops();
        self.save(false);
    }

    pub fn add(&mut self, tracks: Vec<Track>, next: bool) {
        if self.queue.is_empty() {
            self.play(tracks, 0);
            return;
        }
        let current = self.track().map(|t| t.path.clone());
        let after = self.order.iter().position(|t| Some(&t.path) == current.as_ref()).map_or(self.order.len(), |i| i + 1);
        let (to, place) = if next { (self.at + 1, after) } else { (self.queue.len(), self.order.len()) };
        self.order.splice(place..place, tracks.iter().cloned());
        self.queue.splice(to..to, tracks);
        self.edited();
    }

    pub fn remove(&mut self, i: usize) {
        if i == self.at {
            return;
        }
        let gone = self.queue.remove(i);
        if let Some(o) = self.order.iter().position(|t| *t == gone) {
            self.order.remove(o);
        }
        if i < self.at {
            self.at -= 1;
        }
        self.edited();
    }

    pub fn key(&mut self, key: char) {
        if self.queue.is_empty() {
            return;
        }
        if key == 's' {
            self.toggle();
        }
        if key == '<' || key == '>' {
            self.skip(key == '>');
        }
    }

    pub fn update(&mut self) {
        let Some((child, socket)) = &mut self.mpv else { return };
        let mut data = [0; 4096];
        while let Ok(n @ 1..) = socket.read(&mut data) {
            self.buffer.push_str(&String::from_utf8_lossy(&data[..n]));
        }
        let ended = !matches!(child.try_wait(), Ok(None));
        while let Some(end) = self.buffer.find('\n') {
            let line: String = self.buffer.drain(..=end).collect();
            let value = line.split("\"data\":").nth(1).and_then(|v| v.split([',', '}']).next()).unwrap_or_default();
            let settled = line.contains("\"request_id\":6,");
            if settled {
                self.waiting = self.waiting.saturating_sub(1);
            }
            let moved = line.contains("\"name\":\"playlist-pos\"") && self.waiting == 0;
            let at = value.parse::<i64>().unwrap_or(-1);
            if moved && at >= 0 && at as usize != self.at {
                self.at = at as usize;
                self.mark(0.0);
                self.save(false);
            }
            if moved && at < 0 {
                self.at = 0;
                self.anchor = 0.0;
                self.since = None;
                self.stop();
                return;
            }
            let pause = line.contains("\"name\":\"pause\"") && self.resume.is_none();
            if pause {
                let now = self.time();
                self.paused = value == "true";
                self.mark(now);
                self.save(false);
            }
            if line.contains("\"event\":\"file-loaded\"") {
                self.loaded = true;
                if let Some(to) = self.resume.take() {
                    self.seek(to);
                    self.send("\"set_property\",\"pause\",false");
                }
            }
            if line.contains("\"event\":\"playback-restart\"") {
                self.request("\"get_property\",\"time-pos\"", 5);
            }
            if line.contains("\"request_id\":5,") {
                self.mark(value.parse().unwrap_or(self.anchor));
            }
        }
        if ended {
            self.stop();
        }
    }

    pub fn draw(&self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32) {
        let Some(track) = self.mpv.as_ref().and(self.track()) else { return };
        let name = gfx::fit(a, &track.title, 1, 0.95, 280.0);
        let w = gfx::text(v, a, &name, vw - 22.0, 456.0, 1, 0.95, [1.0, 1.0, 1.0, 0.8], 1.0);
        gfx::icon(v, a, if self.paused { "pause" } else { "play" }, vw - 36.0 - w, 456.0, 18.0, [1.0, 1.0, 1.0, 0.8], 0.0);
    }
}
