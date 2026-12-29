use crate::Item;
use std::sync::mpsc::{Receiver, Sender};

type Job = (&'static str, std::io::Result<std::process::Output>);

pub struct Country {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    names: Vec<(String, String)>,
    chosen: String,
    active: String,
    job: String,
    note: &'static str,
}

fn run(tx: &Sender<Job>, tag: &'static str, program: &'static str, args: Vec<String>) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = std::process::Command::new(program).args(args).output();
        let _ = tx.send((tag, out));
    });
}

impl Country {
    pub fn new() -> Country {
        let (tx, rx) = std::sync::mpsc::channel();
        let root = std::env::var("PSPI_ROOT").unwrap_or_default();
        let table = std::fs::read_to_string(format!("{root}/usr/share/zoneinfo/iso3166.tab")).unwrap_or_default();
        let rules = std::fs::read(format!("{root}/usr/lib/firmware/regulatory.db")).unwrap_or_default();
        let known: Vec<&[u8]> = rules.get(8..).unwrap_or_default().chunks(4).take_while(|c| c[0] != 0).map(|c| &c[..2]).collect();
        let rows = table.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t'));
        let mut names: Vec<(String, String)> = rows.filter(|r| known.contains(&r.0.as_bytes())).map(|r| (r.0.into(), r.1.into())).collect();
        names.sort_by(|a, b| a.1.cmp(&b.1));
        Country { tx, rx, names, chosen: String::new(), active: String::new(), job: String::new(), note: "" }
    }

    pub fn poll(&mut self) {
        run(&self.tx, "reg", "iw", vec!["reg".into(), "get".into()]);
    }

    pub fn act(&mut self, item: &Item, key: char, opens: bool, path: &mut Vec<usize>, pos: &mut Vec<f32>) {
        let menu = opens && (item.setting == "country" || item.setting == "countries");
        if let Some(at) = item.items.iter().position(|i| menu && i.info == "In use") {
            path[pos.len() - 1] = at;
            *pos.last_mut().unwrap() = at as f32;
        }
        let pick = key == 'a' && item.setting == "pick-country" && self.job.is_empty();
        if pick {
            self.job = item.key.clone();
            self.note = "";
            run(&self.tx, "start", "systemctl", vec!["start".into(), format!("pspi-country@{}.service", item.key)]);
            path.truncate(2);
            pos.truncate(2);
        }
    }

    pub fn update(&mut self) -> bool {
        let mut changed = false;
        while let Ok((tag, out)) = self.rx.try_recv() {
            changed = true;
            let ok = out.as_ref().is_ok_and(|o| o.status.success());
            if tag == "reg" {
                let root = std::env::var("PSPI_ROOT").unwrap_or_default();
                let conf = std::fs::read_to_string(format!("{root}/etc/sysconfig/regdomain")).unwrap_or_default();
                let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                self.chosen = conf.lines().find_map(|l| l.strip_prefix("COUNTRY=")).unwrap_or("").to_string();
                self.active = text.lines().find_map(|l| l.strip_prefix("country ")?.split(':').next()).unwrap_or("").to_string();
            }
            if tag == "start" {
                self.job.clear();
                self.note = if ok { "" } else { "Could not change the country" };
                self.poll();
            }
        }
        changed
    }

    pub fn item(&self) -> Item {
        let name = |code: &str| self.names.iter().find(|n| n.0 == code).map(|n| n.1.clone());
        let auto = self.chosen.is_empty();
        let row = |name: String, info: &str, setting: &str, key: &str| Item { name, info: info.into(), icon: "gear".into(), setting: setting.into(), key: key.into(), ..Default::default() };
        let mut items = vec![row("Automatic".into(), if auto { "In use" } else { "Follows the time zone and the network" }, "pick-country", "auto")];
        for (code, name) in &self.names {
            let used = *code == self.chosen;
            let initial = name.chars().next().unwrap_or(' ').to_string();
            let fresh = items.last().is_none_or(|i| i.name != initial);
            if fresh {
                items.push(row(initial, "", "countries", ""));
            }
            let group = items.last_mut().unwrap();
            group.items.push(row(name.clone(), if used { "In use" } else { code }, "pick-country", code));
            if used {
                group.info = "In use".into();
            }
        }
        for group in items.iter_mut().filter(|i| !i.items.is_empty() && i.info.is_empty()) {
            let (first, last) = (&group.items[0].name, &group.items[group.items.len() - 1].name);
            group.info = if first == last { first.clone() } else { format!("{first} to {last}") };
        }
        let mut info = name(&self.chosen).unwrap_or(self.chosen.clone());
        if auto {
            info = name(&self.active).map_or("Automatic, not known yet".into(), |n| format!("Automatic, {n}"));
        }
        if !self.job.is_empty() {
            info = "Changing".into();
        }
        if !self.note.is_empty() {
            info = self.note.into();
        }
        Item { items, ..row("Country".into(), &info, "country", "") }
    }
}
