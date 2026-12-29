use crate::Item;
use std::sync::mpsc::{Receiver, Sender};

type Job = (&'static str, std::io::Result<std::process::Output>);

pub struct System {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    on: Option<bool>,
    job: &'static str,
    note: String,
    dirty: bool,
}

fn systemctl(tx: &Sender<Job>, verb: &'static str, unit: String) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = std::process::Command::new("systemctl").args([verb, &unit]).output();
        let _ = tx.send((verb, out));
    });
}

impl System {
    pub fn new() -> System {
        let (tx, rx) = std::sync::mpsc::channel();
        System { tx, rx, on: None, job: "", note: String::new(), dirty: true }
    }

    pub fn key(&mut self, item: Option<&Item>, key: char) {
        let setting = item.map_or("", |i| i.setting.as_str());
        let open = (key == 'a' || key == 'r') && setting == "system";
        if open {
            systemctl(&self.tx, "is-enabled", "sshd.service".into());
        }
        let toggle = key == 'a' && setting == "ssh" && self.job.is_empty() && self.on.is_some();
        if toggle {
            self.job = if self.on == Some(true) { "disable" } else { "enable" };
            self.note.clear();
            self.dirty = true;
            systemctl(&self.tx, "start", format!("pspi-sshd@{}.service", self.job));
        }
    }

    pub fn update(&mut self, cats: &mut [Item]) {
        while let Ok((verb, out)) = self.rx.try_recv() {
            self.dirty = true;
            let failed = verb == "start" && !out.as_ref().is_ok_and(|o| o.status.success());
            if failed {
                self.note = format!("Could not turn it {}", if self.job == "enable" { "on" } else { "off" });
            }
            if verb == "is-enabled" {
                self.on = out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled");
            }
            if verb == "start" {
                self.job = "";
                systemctl(&self.tx, "is-enabled", "sshd.service".into());
            }
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut info = "Checking".to_string();
        if self.on == Some(true) {
            info = "On, remote login over the network".into();
        }
        if self.on == Some(false) {
            info = "Off, remote login over the network".into();
        }
        if self.job == "enable" {
            info = "Turning on".into();
        }
        if self.job == "disable" {
            info = "Turning off".into();
        }
        if !self.note.is_empty() {
            info = self.note.clone();
        }
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).flat_map(|i| i.items.iter_mut()).filter(|i| i.setting == "ssh") {
            item.info = info.clone();
        }
    }
}
