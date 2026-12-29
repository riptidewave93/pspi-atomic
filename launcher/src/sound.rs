use crate::{Item, list};
use std::sync::mpsc::{Receiver, Sender};

type Job = (String, std::io::Result<std::process::Output>);

const VOLUME: &str = "/usr/libexec/pspi/volume";

pub struct Sound {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    sinks: Vec<(String, String, bool)>,
    level: f32,
    muted: bool,
    ready: bool,
    pending: bool,
    polled: f32,
    dirty: bool,
}

fn run(tx: &Sender<Job>, tag: &str, cmd: &str, args: &[&str]) {
    let job = (tx.clone(), tag.to_string(), cmd.to_string());
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    std::thread::spawn(move || {
        let out = std::process::Command::new(&job.2).args(&args).output();
        let _ = job.0.send((job.1, out));
    });
}

impl Sound {
    pub fn new() -> Sound {
        let (tx, rx) = std::sync::mpsc::channel();
        Sound { tx, rx, sinks: vec![], level: 0.0, muted: false, ready: false, pending: false, polled: -10.0, dirty: true }
    }

    pub fn key(&mut self, item: Option<&Item>, key: char) -> bool {
        let act = item.map_or("", |i| i.setting.as_str());
        let target = item.map_or(String::new(), |i| i.key.clone());
        let slide = act == "volume" && (key == 'l' || key == 'r');
        if slide {
            run(&self.tx, "set", VOLUME, &[if key == 'l' { "down" } else { "up" }]);
        }
        if act == "mute" && key == 'a' {
            run(&self.tx, "set", VOLUME, &["mute"]);
        }
        if act == "output" && key == 'a' {
            run(&self.tx, "set", "wpctl", &["set-default", &target]);
        }
        slide
    }

    pub fn update(&mut self, cats: &mut [Item], cat: usize, path: &mut [usize], time: f32) {
        let open = path.len() > 1 && list(cats, cat, path, 0)[path[0]].setting == "sound";
        if open && !self.pending && time - self.polled > 0.5 {
            self.polled = time;
            self.pending = true;
            run(&self.tx, "status", "wpctl", &["status"]);
        }
        while let Ok((tag, out)) = self.rx.try_recv() {
            self.dirty = true;
            if tag != "status" {
                self.polled = -10.0;
            }
            if tag == "status" {
                self.pending = false;
                self.ready = true;
                self.sinks.clear();
                let stdout = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                let mut section = 0;
                for line in stdout.lines() {
                    let header = line.contains('─');
                    if header && section == 1 {
                        section = 2;
                    }
                    if header && section == 0 && line.ends_with("Sinks:") {
                        section = 1;
                    }
                    let entry = line.trim_start_matches([' ', '│']);
                    let sink = entry.trim_start_matches(['*', ' ']).split_once(". ").filter(|(id, _)| section == 1 && id.parse::<u32>().is_ok());
                    if let Some((id, rest)) = sink {
                        let (name, vol) = rest.split_once(" [vol: ").unwrap_or((rest, ""));
                        let default = entry.starts_with('*');
                        if default {
                            self.level = vol.split([' ', ']']).next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                            self.muted = vol.contains("MUTED");
                        }
                        self.sinks.push((id.to_string(), name.trim().to_string(), default));
                    }
                }
            }
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut menu = vec![];
        let found = self.sinks.iter().any(|s| s.2);
        if !found {
            let name = if self.ready { "No sound output" } else { "Sound" };
            let info = if self.ready { "No audio device was found" } else { "Checking" };
            menu.push(Item { name: name.into(), info: info.into(), icon: "sound".into(), ..Default::default() });
        }
        if found {
            let percent = (self.level * 100.0).round();
            let info = if self.muted { format!("{percent}%, muted") } else { format!("{percent}%, left and right change it") };
            menu.push(Item { name: "Volume".into(), info, icon: "sound".into(), setting: "volume".into(), level: Some(self.level.min(1.0)), ..Default::default() });
            let info = if self.muted { "On" } else { "Off" };
            menu.push(Item { name: "Mute".into(), info: info.into(), icon: "close".into(), setting: "mute".into(), ..Default::default() });
        }
        for (id, name, default) in self.sinks.iter().filter(|_| self.sinks.len() > 1) {
            let info = if *default { "Output in use" } else { "Output" };
            menu.push(Item { name: name.clone(), info: info.into(), icon: "sound".into(), setting: "output".into(), key: id.clone(), ..Default::default() });
        }
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "sound") {
            item.items = menu.clone();
        }
        if open {
            path[1] = path[1].min(menu.len() - 1);
        }
    }
}
