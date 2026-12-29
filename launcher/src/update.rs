use crate::Item;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, Sender};

type Job = (&'static str, std::io::Result<std::process::Output>);

const TIMER: &str = "pspi-update.timer";
const SEARCH: &str = "pspi-update@now.service";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Status {
    state: String,
    percent: u32,
    size: u32,
    reason: String,
    version: String,
    staged: String,
}

pub struct Update {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    auto: Option<bool>,
    job: &'static str,
    note: &'static str,
    searching: bool,
    failed: bool,
    status: Status,
    version: String,
    polled: f32,
}

fn systemctl(tx: &Sender<Job>, verb: &'static str, unit: &'static str) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = std::process::Command::new("systemctl").args([verb, unit]).output();
        let _ = tx.send((unit, out));
    });
}

impl Update {
    pub fn new() -> Update {
        let (tx, rx) = std::sync::mpsc::channel();
        let root = std::env::var("PSPI_ROOT").unwrap_or_default();
        let release = std::fs::read_to_string(format!("{root}/usr/lib/os-release")).unwrap_or_default();
        let version = release.lines().find_map(|l| l.strip_prefix("IMAGE_VERSION=")).unwrap_or("unknown").trim_matches('"').to_string();
        Update { tx, rx, auto: None, job: "", note: "", searching: false, failed: false, status: Status::default(), version, polled: -10.0 }
    }

    pub fn key(&mut self, item: Option<&Item>, key: char, path: &mut Vec<usize>, pos: &mut Vec<f32>) -> bool {
        let setting = item.map_or("", |i| i.setting.as_str());
        let open = (key == 'a' || key == 'r') && setting == "system";
        if open {
            systemctl(&self.tx, "is-enabled", TIMER);
        }
        let toggle = key == 'a' && setting == "autoupdate" && self.job.is_empty() && self.auto.is_some();
        if toggle {
            self.job = if self.auto == Some(true) { "pspi-autoupdate@disable.service" } else { "pspi-autoupdate@enable.service" };
            self.note = "";
            systemctl(&self.tx, "start", self.job);
        }
        let search = key == 'a' && setting == "update" && !self.searching && item.is_some_and(|i| i.items.is_empty());
        if search {
            self.searching = true;
            self.failed = false;
            systemctl(&self.tx, "start", SEARCH);
        }
        let later = key == 'a' && setting == "later";
        if later {
            path.pop();
            pos.pop();
        }
        later
    }

    pub fn update(&mut self, cats: &mut [Item], cat: usize, path: &mut Vec<usize>, pos: &mut Vec<f32>, time: f32) {
        let mut found = false;
        while let Ok((unit, out)) = self.rx.try_recv() {
            self.polled = -10.0;
            let ok = out.as_ref().is_ok_and(|o| o.status.success());
            if unit == TIMER {
                self.auto = out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled");
            }
            if unit == SEARCH {
                self.searching = false;
                self.failed = !ok;
                found = ok;
            }
            if unit == self.job {
                self.job = "";
                if !ok {
                    self.note = if self.auto == Some(true) { "Could not turn it off" } else { "Could not turn it on" };
                }
                systemctl(&self.tx, "is-enabled", TIMER);
            }
        }
        if time - self.polled < 0.5 {
            return;
        }
        self.polled = time;
        let root = std::env::var("PSPI_ROOT").unwrap_or_default();
        let text = std::fs::read_to_string(format!("{root}/run/pspi-update/status")).unwrap_or_default();
        self.status = toml::from_str(&text).unwrap_or_default();
        let s = &self.status;
        if !s.version.is_empty() {
            self.version = s.version.clone();
        }
        let missing = found && s.state.is_empty();
        self.failed |= missing;

        let mut auto = "Checking";
        if self.auto == Some(true) {
            auto = "On, downloads in the background, never restarts";
        }
        if self.auto == Some(false) {
            auto = "Off";
        }
        if self.job.ends_with("enable.service") {
            auto = "Turning on";
        }
        if self.job.ends_with("disable.service") {
            auto = "Turning off";
        }
        if !self.note.is_empty() {
            auto = self.note;
        }

        let downloading = s.state == "downloading";
        let installing = s.state == "installing";
        let mut info = format!("Check now, running {}", self.version);
        if s.state == "current" {
            info = format!("Up to date, running {}", self.version);
        }
        if s.state == "held" {
            info = "On an older version, select for the newest".into();
        }
        if s.state == "offline" {
            info = "No network, connect to Wi-Fi first".into();
        }
        if s.state == "failed" {
            info = format!("Failed, {}", s.reason);
        }
        if self.failed {
            info = "Failed, could not start the search".into();
        }
        if s.state == "ready" {
            info = format!("Ready, restart to apply {}", s.staged);
        }
        if self.searching || s.state == "checking" {
            info = "Checking for updates".into();
        }
        if downloading {
            info = format!("Downloading, {}% of {} MB", s.percent, s.size);
        }
        if installing {
            info = "Installing, this can take a few minutes".into();
        }
        let row = |name: String, info: &str, icon: &str| Item { name, info: info.into(), icon: icon.into(), ..Default::default() };
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).flat_map(|i| i.items.iter_mut()) {
            if item.setting == "autoupdate" {
                item.info = auto.into();
            }
            if item.setting == "update" {
                item.info = info.clone();
                item.level = downloading.then_some(s.percent as f32 / 100.0);
                if !s.staged.is_empty() {
                    item.items = vec![
                        Item { setting: "later".into(), ..row("Later".into(), "The update applies at the next restart", "clock") },
                        Item { command: Some("systemctl --no-wall reboot".into()), ..row("Restart Now".into(), "Apply the update", "restart") },
                        row(format!("New {}", s.staged), "Downloaded, waiting for a restart", "info"),
                        row(format!("Current {}", self.version), "Running now", "info"),
                    ];
                }
            }
        }
        let here = path.len() == 2 && cats[cat].items[path[0]].items.get(path[1]).is_some_and(|i| i.setting == "update");
        let ask = found && here && s.state == "ready";
        if ask {
            path.push(0);
            pos.push(0.0);
        }
    }
}
