use crate::{Item, country, gfx, keyboard, list};
use std::sync::mpsc::{Receiver, Sender};

type Job = (String, String, std::io::Result<std::process::Output>);

const WARN: [f32; 3] = [1.0, 0.42, 0.36];
const BANDS: [(&str, &str, &str); 3] = [
    ("Auto (prefer 5 GHz)", "5 GHz when in range, else 2.4 GHz", ""),
    ("5 GHz only", "Never joins on 2.4 GHz", "a"),
    ("2.4 GHz only", "Never joins on 5 GHz", "bg"),
];
const PROFILE: &str = "ipv4.method,ipv4.addresses,ipv4.gateway,ipv4.dns,802-11-wireless.band";
const SCAN: [&str; 8] = ["-t", "-f", "IN-USE,SSID,SECURITY,SIGNAL,FREQ", "device", "wifi", "list", "--rescan", "yes"];

struct Network {
    ssid: String,
    signal: u32,
    active: bool,
    open: bool,
    enterprise: bool,
    fast: bool,
}

pub struct Wifi {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    nets: Vec<Network>,
    saved: Vec<(String, String)>,
    profiles: std::collections::HashMap<String, Vec<String>>,
    device: String,
    state: u32,
    active: String,
    ip: String,
    blocked: bool,
    ready: bool,
    scanning: bool,
    busy: String,
    note: String,
    pending: usize,
    polled: f32,
    open: bool,
    dirty: bool,
    entry: Option<(keyboard::Keyboard, String, String)>,
    country: country::Country,
}

fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        let escaped = c == '\\';
        if escaped {
            out.last_mut().unwrap().extend(chars.next());
        }
        if c == ':' {
            out.push(String::new());
        }
        if !escaped && c != ':' {
            out.last_mut().unwrap().push(c);
        }
    }
    out
}

fn nmcli(tx: &Sender<Job>, tag: &str, key: &str, args: &[&str]) {
    let job = (tx.clone(), tag.to_string(), key.to_string());
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    std::thread::spawn(move || {
        let out = std::process::Command::new("nmcli").args(&args).output();
        let _ = job.0.send((job.1, job.2, out));
    });
}

pub fn radio() -> Option<(bool, usize)> {
    let root = std::env::var("PSPI_ROOT").unwrap_or_default();
    let mut wlan = false;
    let mut off = false;
    for e in std::fs::read_dir(format!("{root}/sys/class/rfkill")).into_iter().flatten().flatten() {
        let field = |f: &str| std::fs::read_to_string(e.path().join(f)).unwrap_or_default().trim().to_string();
        let radio = field("type") == "wlan";
        wlan |= radio;
        off |= radio && (field("soft") == "1" || field("hard") == "1");
    }
    let net = std::fs::read_dir(format!("{root}/sys/class/net")).into_iter().flatten().flatten();
    let iface = net.map(|e| e.path()).filter(|p| p.join("wireless").is_dir()).min();
    let state = iface.as_ref().and_then(|p| std::fs::read_to_string(p.join("operstate")).ok());
    let up = state.as_deref().is_some_and(|s| s.trim() == "up");
    let name = iface.as_ref().and_then(|p| p.file_name()).map(|n| format!("{}:", n.to_string_lossy())).unwrap_or_default();
    let wireless = std::fs::read_to_string(format!("{root}/proc/net/wireless")).unwrap_or_default();
    let link = wireless.lines().find_map(|l| l.trim().strip_prefix(name.as_str()).filter(|_| !name.is_empty())).and_then(|l| l.split_whitespace().nth(1));
    let quality = link.and_then(|q| q.trim_end_matches('.').parse::<f32>().ok()).unwrap_or(0.0);
    let bars = if up && !off { ((quality / 70.0 * 3.0).ceil() as usize).clamp(1, 3) } else { 0 };
    (wlan || iface.is_some()).then_some((off, bars))
}

impl Wifi {
    pub fn new() -> Wifi {
        let (tx, rx) = std::sync::mpsc::channel();
        Wifi {
            tx,
            rx,
            nets: vec![],
            saved: vec![],
            profiles: Default::default(),
            device: String::new(),
            state: 0,
            active: String::new(),
            ip: String::new(),
            blocked: false,
            ready: false,
            scanning: false,
            busy: String::new(),
            note: String::new(),
            pending: 0,
            polled: -10.0,
            open: false,
            dirty: true,
            entry: None,
            country: country::Country::new(),
        }
    }

    fn ask(&mut self, title: &str, text: &str, secret: bool, layouts: &'static [usize], purpose: &str, target: &str) {
        self.entry = Some((keyboard::Keyboard::new(title, text, secret, layouts), purpose.into(), target.into()));
    }

    fn twins(&self, uuid: &str) -> Vec<String> {
        let twin = self.saved.iter().find(|s| s.1 == uuid).map_or(String::new(), |s| format!("{} 5 GHz", s.0));
        self.saved.iter().filter(|s| s.0 == twin).map(|s| s.1.clone()).collect()
    }

    pub fn typing(&mut self, key: char, path: &mut Vec<usize>, pos: &mut Vec<f32>) -> bool {
        let Some((k, purpose, target)) = self.entry.as_mut() else {
            return false;
        };
        let outcome = k.key(key);
        let done = outcome == keyboard::Outcome::Done;
        let (purpose, target, text) = (purpose.clone(), target.clone(), k.text.clone());
        if outcome != keyboard::Outcome::Typing {
            self.entry = None;
        }
        let join = done && (purpose == "password" || purpose == "hiddenpw");
        if join {
            let mut args = vec!["-w", "45", "device", "wifi", "connect", target.as_str()];
            if !text.is_empty() {
                args.extend(["password", text.as_str()]);
            }
            if purpose == "hiddenpw" {
                args.extend(["hidden", "yes"]);
            }
            self.busy = target.clone();
            self.note.clear();
            nmcli(&self.tx, "join", &target, &args);
            path.truncate(2);
            pos.truncate(2);
        }
        if done && purpose == "hidden" && !text.is_empty() {
            self.ask(&format!("Password for {text}, empty if open"), "", true, keyboard::LETTERS, "hiddenpw", &text);
        }
        let address = done && purpose == "address";
        let cidr = if text.contains('/') { text.clone() } else { format!("{text}/24") };
        let mut targets = self.twins(&target);
        targets.push(target);
        for target in &targets {
            if address && !text.is_empty() {
                nmcli(&self.tx, "modify", target, &["connection", "modify", "uuid", target, "ipv4.method", "manual", "ipv4.addresses", &cidr]);
            }
            if address && text.is_empty() {
                nmcli(&self.tx, "modify", target, &["connection", "modify", "uuid", target, "ipv4.method", "auto", "ipv4.addresses", "", "ipv4.gateway", ""]);
            }
            if done && (purpose == "gateway" || purpose == "dns") {
                nmcli(&self.tx, "modify", target, &["connection", "modify", "uuid", target, &format!("ipv4.{purpose}"), &text]);
            }
        }
        true
    }

    pub fn act(&mut self, item: &Item, key: char, opens: bool, path: &mut Vec<usize>, pos: &mut Vec<f32>) {
        self.country.act(item, key, opens, path, pos);
        let profile = self.saved.iter().find(|s| opens && item.setting == "network" && s.0 == item.key);
        if let Some((_, u)) = profile {
            nmcli(&self.tx, "profile", u, &["-t", "-f", PROFILE, "connection", "show", "uuid", u]);
        }
        let act = if key == 'a' { item.setting.as_str() } else { "" };
        let target = item.key.clone();
        let connect = act == "connect";
        let fast = self.nets.iter().any(|n| n.ssid == target && n.fast);
        let twin = format!("{target} 5 GHz");
        let preferred = self.saved.iter().find(|s| connect && fast && s.0 == twin);
        let uuid = preferred.or(self.saved.iter().find(|s| connect && s.0 == target)).map(|s| s.1.clone());
        let open = self.nets.iter().any(|n| n.ssid == target && n.open);
        let band = BANDS.iter().find(|b| act == "band" && b.0 == item.name);
        let single = band.is_some_and(|b| !b.2.is_empty());
        let ask = connect && uuid.is_none() && !open;
        let leave = (connect && !ask) || act == "forget";
        let field = act == "address" || act == "gateway" || act == "dns";
        if connect || field || act == "disconnect" || act == "forget" || act == "scan" {
            self.note.clear();
        }
        if let Some(u) = &uuid {
            nmcli(&self.tx, "connect", &target, &["-w", "45", "connection", "up", "uuid", u]);
        }
        if connect && uuid.is_none() && open {
            nmcli(&self.tx, "join", &target, &["-w", "45", "device", "wifi", "connect", &target]);
        }
        if connect && !ask {
            self.busy = target.clone();
        }
        if ask {
            self.ask(&format!("Password for {target}"), "", true, keyboard::LETTERS, "password", &target);
        }
        if act == "disconnect" {
            nmcli(&self.tx, "done", "", &["device", "disconnect", &target]);
        }
        let twins = self.twins(&target);
        let mut gone = vec!["connection", "delete"];
        if act == "forget" {
            gone.extend(["uuid", target.as_str()]);
        }
        if act == "forget" || single {
            gone.extend(twins.iter().flat_map(|t| ["uuid", t.as_str()]));
        }
        if gone.len() > 2 {
            nmcli(&self.tx, "done", "", &gone);
        }
        if let Some(b) = band {
            nmcli(&self.tx, "band", &target, &["connection", "modify", "uuid", &target, "802-11-wireless.band", b.2]);
            path.truncate(3);
            pos.truncate(3);
        }
        if act == "scan" {
            self.scanning = true;
            nmcli(&self.tx, "scan", "", &SCAN);
        }
        if act == "hidden" {
            self.ask("Network name", "", false, keyboard::LETTERS, "hidden", "");
        }
        if field {
            let mut title = "IP address and prefix, empty for automatic";
            let mut i = 1;
            if act == "gateway" {
                title = "Gateway";
                i = 2;
            }
            if act == "dns" {
                title = "DNS servers, empty for automatic";
                i = 3;
            }
            let text = self.profiles.get(&target).and_then(|p| p.get(i)).cloned().unwrap_or_default();
            self.ask(title, &text, false, keyboard::DIGITS, act, &target);
        }
        if leave {
            path.truncate(2);
            pos.truncate(2);
        }
        self.dirty |= !act.is_empty();
    }

    pub fn update(&mut self, cats: &mut [Item], cat: usize, path: &mut Vec<usize>, pos: &mut Vec<f32>, time: f32, signal: Option<(bool, usize)>) {
        let open = path.len() > 1 && list(cats, cat, path, 0)[path[0]].setting == "wifi";
        let due = open && self.pending == 0 && time - self.polled > 3.0;
        if due {
            self.polled = time;
            self.pending = 3;
            self.blocked = signal.is_some_and(|r| r.0);
            self.country.poll();
            nmcli(&self.tx, "devices", "", &["-t", "-f", "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS", "device", "show"]);
            nmcli(&self.tx, "list", "", &["-t", "-f", "IN-USE,SSID,SECURITY,SIGNAL,FREQ", "device", "wifi", "list", "--rescan", "no"]);
            nmcli(&self.tx, "saved", "", &["-t", "-f", "NAME,UUID,TYPE", "connection", "show"]);
        }
        if open && !self.open && !self.blocked {
            self.scanning = true;
            nmcli(&self.tx, "scan", "", &SCAN);
        }
        self.open = open;
        self.dirty |= self.country.update();
        while let Ok((tag, key, out)) = self.rx.try_recv() {
            self.dirty = true;
            let ok = out.as_ref().is_ok_and(|o| o.status.success());
            let stdout = out.as_ref().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            let stderr = out.as_ref().map(|o| String::from_utf8_lossy(&o.stderr).into_owned()).unwrap_or_else(|e| e.to_string());
            let err = stderr.trim().lines().last().unwrap_or("").rsplit(": ").next().unwrap_or("").to_string();
            let polled = tag == "devices" || tag == "list" || tag == "saved";
            self.pending -= polled as usize;
            self.ready |= polled && self.pending == 0;
            if tag == "devices" {
                (self.device, self.state, self.active, self.ip) = (String::new(), 0, String::new(), String::new());
                let (mut name, mut ours) = ("", false);
                for (k, v) in stdout.lines().filter_map(|l| l.split_once(':')) {
                    if k == "GENERAL.DEVICE" {
                        name = v;
                    }
                    if k == "GENERAL.TYPE" {
                        ours = v == "wifi" && self.device.is_empty();
                    }
                    if ours && k == "GENERAL.TYPE" {
                        self.device = name.to_string();
                    }
                    if ours && k == "GENERAL.STATE" {
                        self.state = v.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
                    }
                    if ours && k == "GENERAL.CONNECTION" {
                        self.active = v.to_string();
                    }
                    if ours && k.starts_with("IP4.ADDRESS") && self.ip.is_empty() {
                        self.ip = v.to_string();
                    }
                }
            }
            if tag == "list" || tag == "scan" {
                self.nets.clear();
                for f in stdout.lines().map(fields).filter(|f| f.len() == 5 && !f[1].is_empty()) {
                    let signal = f[3].parse().unwrap_or(0);
                    let on = f[0] == "*";
                    let fast = f[4].split(' ').next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| (4900..5925).contains(&m));
                    let known = self.nets.iter_mut().find(|n| n.ssid == f[1]);
                    let fresh = known.is_none();
                    if let Some(n) = known {
                        n.signal = n.signal.max(signal);
                        n.active |= on;
                        n.fast |= fast;
                    }
                    let open = f[2].is_empty() || f[2] == "--" || f[2].contains("OWE");
                    if fresh {
                        self.nets.push(Network { ssid: f[1].clone(), signal, active: on, open, enterprise: f[2].contains("802.1X"), fast });
                    }
                }
            }
            if tag == "scan" {
                self.scanning = false;
            }
            if tag == "saved" {
                self.saved = stdout.lines().map(fields).filter(|f| f.len() == 3 && f[2] == "802-11-wireless").map(|f| (f[0].clone(), f[1].clone())).collect();
            }
            if tag == "profile" && ok {
                self.profiles.insert(key.clone(), stdout.lines().filter_map(|l| l.split_once(':')).map(|(_, v)| v.to_string()).collect());
            }
            let name = self.saved.iter().find(|s| s.1 == key).map_or(String::new(), |s| s.0.clone());
            let any = self.profiles.get(&key).and_then(|p| p.get(4)).is_some_and(|b| b.is_empty());
            let lone = tag == "profile" && ok && any && !name.is_empty() && self.twins(&key).is_empty();
            if lone {
                nmcli(&self.tx, "clone", &name, &["connection", "clone", "uuid", &key, &format!("{name} 5 GHz")]);
            }
            let connect = tag == "connect" || tag == "join";
            if tag == "join" && ok {
                nmcli(&self.tx, "clone", &key, &["connection", "clone", "id", &key, &format!("{key} 5 GHz")]);
            }
            if tag == "clone" && ok {
                nmcli(&self.tx, "twin", &key, &["connection", "modify", "id", &format!("{key} 5 GHz"), "802-11-wireless.band", "a", "connection.autoconnect-priority", "10"]);
            }
            let switch = tag == "twin" && ok && self.state == 100 && self.active == key && self.nets.iter().any(|n| n.ssid == key && n.fast);
            if switch {
                self.busy = key.clone();
                nmcli(&self.tx, "connect", &key, &["-w", "45", "connection", "up", "id", &format!("{key} 5 GHz")]);
            }
            let acted = connect || tag == "done" || tag == "modify" || tag == "apply" || tag == "band" || tag == "clone" || tag == "twin";
            if acted {
                self.note = if ok { String::new() } else { err.clone() };
                self.polled = -10.0;
            }
            if connect {
                self.busy.clear();
            }
            let wrong = connect && !ok && (err.contains("Secrets were required") || err.contains("No valid secrets"));
            if wrong {
                self.note = format!("Wrong password for {key}");
            }
            if wrong && open && self.entry.is_none() {
                self.ask(&format!("Wrong password, try again for {key}"), "", true, keyboard::LETTERS, "password", &key);
            }
            if (tag == "modify" || tag == "band") && ok {
                nmcli(&self.tx, "profile", &key, &["-t", "-f", PROFILE, "connection", "show", "uuid", &key]);
            }
            let live = tag == "modify" && ok && self.state == 100 && self.saved.iter().any(|s| s.1 == key && s.0 == self.active);
            if live {
                nmcli(&self.tx, "apply", "", &["device", "reapply", &self.device]);
            }
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut menu = vec![];
        let mut status = Item { name: "Wi-Fi".into(), info: "Checking".into(), icon: "signal3".into(), ..Default::default() };
        if self.ready {
            status.name = "No Wi-Fi device".into();
            status.info = "No Wi-Fi hardware was found".into();
        }
        if self.ready && self.state == 20 {
            status.name = "Wi-Fi is unavailable".into();
            status.info = "NetworkManager cannot use the Wi-Fi device".into();
        }
        if self.blocked {
            status.name = "Wi-Fi is off".into();
            status.info = "Turn the Wi-Fi switch on to find networks".into();
        }
        let usable = self.ready && !self.blocked && !self.device.is_empty() && self.state != 20;
        if !usable {
            menu.push(status);
        }
        let mut order: Vec<&Network> = self.nets.iter().filter(|_| usable).collect();
        order.sort_by_key(|n| (!n.active, !self.saved.iter().any(|s| s.0 == n.ssid), std::cmp::Reverse(n.signal)));
        for n in order {
            let uuid = self.saved.iter().find(|s| s.0 == n.ssid).map(|s| s.1.clone());
            let mut kind = "Secured";
            if n.open {
                kind = "Open";
            }
            if n.enterprise {
                kind = "Enterprise, not supported";
            }
            if uuid.is_some() {
                kind = "Saved";
            }
            if n.active {
                kind = "Connected";
            }
            let mut sub = vec![];
            if n.active {
                sub.push(Item { name: "Disconnect".into(), icon: "close".into(), setting: "disconnect".into(), key: self.device.clone(), ..Default::default() });
            }
            let joinable = !n.active && (uuid.is_some() || !n.enterprise);
            let info = if uuid.is_none() && !n.open { "Asks for the password" } else { "" };
            if joinable {
                sub.push(Item { name: "Connect".into(), info: info.into(), icon: "signal3".into(), setting: "connect".into(), key: n.ssid.clone(), ..Default::default() });
            }
            if let Some(u) = uuid {
                let p = self.profiles.get(&u);
                let value = |i: usize, empty: &str| p.and_then(|p| p.get(i)).filter(|v| !v.is_empty()).map_or(empty.to_string(), |v| v.clone());
                let manual = p.and_then(|p| p.first()).is_some_and(|m| m == "manual");
                let address = if manual { value(1, "None") } else { "Automatic (DHCP)".into() };
                let row = |name: &str, info: String, setting: &str| Item { name: name.into(), info, icon: "gear".into(), setting: setting.into(), key: u.clone(), ..Default::default() };
                sub.push(row("IP address", if p.is_some() { address } else { "Loading".into() }, "address"));
                if manual {
                    sub.push(row("Gateway", value(2, "None"), "gateway"));
                }
                sub.push(row("DNS", value(3, "Automatic"), "dns"));
                let current = BANDS.iter().find(|b| b.2 == value(4, "")).unwrap_or(&BANDS[0]).0;
                let choice = |b: &(&str, &str, &str)| Item { name: b.0.into(), info: if b.0 == current { "In use" } else { b.1 }.into(), icon: "wifi".into(), setting: "band".into(), key: u.clone(), ..Default::default() };
                sub.push(Item { items: BANDS.iter().map(choice).collect(), ..row("Band", if p.is_some() { current.into() } else { "Loading".into() }, "bands") });
                sub.push(Item { name: "Forget".into(), info: "Delete the password and settings".into(), icon: "close".into(), setting: "forget".into(), key: u.clone(), ..Default::default() });
            }
            let icon = ["signal1", "signal2", "signal3"][(n.signal as usize * 3 / 101).min(2)];
            let info = format!("{kind}  {}%", n.signal);
            menu.push(Item { name: n.ssid.clone(), info, icon: icon.into(), items: sub, setting: "network".into(), key: n.ssid.clone(), ..Default::default() });
        }
        if usable {
            let info = if self.scanning { "Searching" } else { "Look for networks" };
            menu.push(Item { name: "Search again".into(), info: info.into(), icon: "restart".into(), setting: "scan".into(), ..Default::default() });
            menu.push(Item { name: "Hidden network".into(), info: "Connect by name".into(), icon: "signal3".into(), setting: "hidden".into(), ..Default::default() });
        }
        menu.push(self.country.item());
        let keep = open.then(|| list(cats, cat, path, 1)[path[1]].clone()).map(|i| (i.setting, i.key));
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "wifi") {
            item.items = menu.clone();
        }
        if let Some(k) = keep {
            let items = list(cats, cat, path, 1);
            let found = items.iter().position(|i| i.setting == k.0 && i.key == k.1);
            let at = found.unwrap_or(path[1].min(items.len() - 1));
            if at != path[1] {
                pos[1] = at as f32;
            }
            path[1] = at;
            let gone = found.is_none() || items[at].items.is_empty();
            if gone {
                path.truncate(2);
                pos.truncate(2);
            }
            if path.len() > 2 {
                path[2] = path[2].min(items[at].items.len() - 1);
            }
        }
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, time: f32, ease: f32, deep: f32) {
        let connected = self.nets.iter().find(|n| n.active).map_or(String::new(), |n| format!("Signal {}%   ", n.signal));
        let mut line = String::from("Not connected");
        if self.state == 100 {
            line = format!("Connected to {}   {connected}{}", self.active, self.ip);
        }
        let joining = !self.busy.is_empty() || (self.state > 30 && self.state < 100);
        let name = if self.busy.is_empty() { &self.active } else { &self.busy };
        if joining {
            line = format!("Connecting to {name}{}", ".".repeat((time * 2.0) as usize % 4));
        }
        if self.blocked {
            line = "Wi-Fi is off, the switch is off".into();
        }
        if self.open {
            let w = gfx::text(v, a, &line, vw - 20.0, 52.0, 1, 0.9, [1.0, 1.0, 1.0, 0.7 * deep], 1.0);
            gfx::text(v, a, &self.note, vw - 38.0 - w, 52.0, 1, 0.9, [WARN[0], WARN[1], WARN[2], deep], 1.0);
        }
        if let Some((k, _, _)) = self.entry.as_mut() {
            k.draw(v, a, vw, time, ease);
        }
    }
}
