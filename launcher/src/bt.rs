use crate::{Item, gfx, keyboard, list};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;
use zbus::blocking::{Connection, connection};
use zbus::fdo;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

type Objects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;
type Reply = async_channel::Sender<Option<String>>;

const WARN: [f32; 3] = [1.0, 0.42, 0.36];
const AGENT: &str = "/org/pspi/agent";
const SCAN: f32 = 30.0;

static BUS: OnceLock<Connection> = OnceLock::new();

enum Event {
    Objects(zbus::Result<Objects>),
    Done(&'static str, String, Option<String>),
    Ask(&'static str, String, String, Option<Reply>),
    Cancel,
}

struct Agent(Sender<Event>);

impl Agent {
    async fn ask(&self, kind: &'static str, device: ObjectPath<'_>, code: String) -> fdo::Result<String> {
        let (tx, rx) = async_channel::bounded(1);
        let _ = self.0.send(Event::Ask(kind, device.to_string(), code, Some(tx)));
        rx.recv().await.ok().flatten().ok_or(fdo::Error::AccessDenied("rejected".into()))
    }
}

#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    fn release(&self) {}

    async fn request_pin_code(&self, device: ObjectPath<'_>) -> fdo::Result<String> {
        self.ask("pin", device, String::new()).await
    }

    async fn request_passkey(&self, device: ObjectPath<'_>) -> fdo::Result<u32> {
        self.ask("passkey", device, String::new()).await?.parse().map_err(|_| fdo::Error::InvalidArgs("not a number".into()))
    }

    async fn request_confirmation(&self, device: ObjectPath<'_>, passkey: u32) -> fdo::Result<()> {
        self.ask("confirm", device, format!("{passkey:06}")).await.map(|_| ())
    }

    async fn request_authorization(&self, device: ObjectPath<'_>) -> fdo::Result<()> {
        self.ask("confirm", device, String::new()).await.map(|_| ())
    }

    fn authorize_service(&self, _device: ObjectPath<'_>, _uuid: String) -> fdo::Result<()> {
        Err(fdo::Error::AccessDenied("not paired".into()))
    }

    fn display_pin_code(&self, device: ObjectPath<'_>, code: String) {
        let _ = self.0.send(Event::Ask("show", device.to_string(), code, None));
    }

    fn display_passkey(&self, device: ObjectPath<'_>, passkey: u32, _entered: u16) {
        let _ = self.0.send(Event::Ask("show", device.to_string(), format!("{passkey:06}"), None));
    }

    fn cancel(&self) {
        let _ = self.0.send(Event::Cancel);
    }
}

#[derive(Default)]
struct Device {
    path: String,
    name: String,
    icon: String,
    paired: bool,
    connected: bool,
    battery: Option<u8>,
}

pub struct Bluetooth {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    adapter: String,
    powered: bool,
    blocked: bool,
    devices: Vec<Device>,
    ready: bool,
    pending: bool,
    polled: f32,
    scanning: Option<f32>,
    job: &'static str,
    busy: String,
    note: String,
    open: bool,
    looked: bool,
    dirty: bool,
    prompt: Option<(&'static str, String, String, Option<Reply>)>,
    entry: Option<keyboard::Keyboard>,
}

fn bus(tx: &Sender<Event>) -> zbus::Result<Connection> {
    if let Some(c) = BUS.get() {
        return Ok(c.clone());
    }
    let c = connection::Builder::system()?.serve_at(AGENT, Agent(tx.clone()))?.method_timeout(Duration::from_secs(90)).build()?;
    Ok(BUS.get_or_init(|| c).clone())
}

fn objects(tx: &Sender<Event>) -> zbus::Result<Objects> {
    let reply = bus(tx)?.call_method(Some("org.bluez"), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())?;
    reply.body().deserialize()
}

fn run(tx: &Sender<Event>, job: &'static str, adapter: &str, path: &str) {
    let (tx, adapter, path) = (tx.clone(), adapter.to_string(), path.to_string());
    std::thread::spawn(move || {
        let act = || -> zbus::Result<()> {
            let c = bus(&tx)?;
            let device = |method: &str| c.call_method(Some("org.bluez"), path.as_str(), Some("org.bluez.Device1"), method, &());
            let radio = |method: &str| c.call_method(Some("org.bluez"), adapter.as_str(), Some("org.bluez.Adapter1"), method, &());
            let set = |path: &str, iface: &str, key: &str, on: bool| c.call_method(Some("org.bluez"), path, Some("org.freedesktop.DBus.Properties"), "Set", &(iface, key, Value::from(on)));
            if job == "on" || job == "off" {
                set(&adapter, "org.bluez.Adapter1", "Powered", job == "on")?;
            }
            if job == "scan" {
                radio("StartDiscovery")?;
            }
            if job == "stop" {
                radio("StopDiscovery")?;
            }
            if job == "forget" {
                c.call_method(Some("org.bluez"), adapter.as_str(), Some("org.bluez.Adapter1"), "RemoveDevice", &ObjectPath::try_from(path.as_str())?)?;
            }
            if job == "disconnect" {
                device("Disconnect")?;
            }
            if job == "cancel" {
                device("CancelPairing")?;
            }
            if job == "pair" {
                let agent = (ObjectPath::try_from(AGENT)?, "KeyboardDisplay");
                let _ = c.call_method(Some("org.bluez"), "/org/bluez", Some("org.bluez.AgentManager1"), "RegisterAgent", &agent);
                device("Pair")?;
            }
            if job == "pair" || job == "connect" {
                set(&path, "org.bluez.Device1", "Trusted", true)?;
                let joined = device("Connect").map(|_| ());
                let already = joined.as_ref().is_err_and(|e| e.to_string().contains("AlreadyConnected"));
                if !already {
                    joined?;
                }
            }
            Ok(())
        };
        let error = act().err().map(|e| match e {
            zbus::Error::MethodError(name, text, _) => format!("{name} {}", text.unwrap_or_default()),
            e => e.to_string(),
        });
        let _ = tx.send(Event::Done(job, path, error));
    });
}

impl Bluetooth {
    pub fn new(on: bool) -> Bluetooth {
        let (tx, rx) = std::sync::mpsc::channel();
        if on {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for _ in 0..30 {
                    let found = objects(&tx).ok().and_then(|o| o.into_iter().find(|(_, i)| i.contains_key("org.bluez.Adapter1")));
                    if let Some((path, _)) = found {
                        run(&tx, "on", path.as_str(), "");
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
        }
        Bluetooth {
            tx,
            rx,
            adapter: String::new(),
            powered: false,
            blocked: false,
            devices: vec![],
            ready: false,
            pending: false,
            polled: -10.0,
            scanning: None,
            job: "",
            busy: String::new(),
            note: String::new(),
            open: false,
            looked: false,
            dirty: true,
            prompt: None,
            entry: None,
        }
    }

    pub fn typing(&mut self, key: char) -> bool {
        let Some((kind, path, _, reply)) = self.prompt.as_ref() else {
            return false;
        };
        let mut answer = None;
        if let Some(k) = self.entry.as_mut() {
            let outcome = k.key(key);
            if outcome == keyboard::Outcome::Done {
                answer = Some(Some(k.text.clone()));
            }
            if outcome == keyboard::Outcome::Cancelled {
                answer = Some(None);
            }
        }
        if *kind == "confirm" && key == 'a' {
            answer = Some(Some(String::new()));
        }
        if self.entry.is_none() && key == 'b' {
            answer = Some(None);
        }
        if *kind == "show" && key == 'b' {
            run(&self.tx, "cancel", &self.adapter, path);
        }
        if let Some(a) = answer {
            if let Some(r) = reply {
                let _ = r.try_send(a);
            }
            self.prompt = None;
            self.entry = None;
        }
        true
    }

    pub fn act(&mut self, item: &Item, key: char, path: &mut Vec<usize>, pos: &mut Vec<f32>) -> Option<bool> {
        let act = item.setting.strip_prefix("bt-").filter(|_| key == 'a' && self.job.is_empty())?;
        self.note.clear();
        self.dirty = true;
        if act == "scan" {
            self.looked = false;
            return None;
        }
        self.job = ["on", "off", "pair", "connect", "disconnect", "forget"].into_iter().find(|j| *j == act)?;
        let power = act == "on" || act == "off";
        if !power {
            self.busy = self.devices.iter().find(|d| d.path == item.key).map_or(String::new(), |d| d.name.clone());
            path.truncate(2);
            pos.truncate(2);
        }
        let quiet = self.scanning.is_some() && act != "disconnect";
        if quiet {
            self.scanning = None;
            run(&self.tx, "stop", &self.adapter, "");
        }
        run(&self.tx, self.job, &self.adapter, &item.key);
        power.then_some(act == "on")
    }

    pub fn update(&mut self, cats: &mut [Item], cat: usize, path: &mut Vec<usize>, pos: &mut Vec<f32>, time: f32) {
        let open = path.len() > 1 && list(cats, cat, path, 0)[path[0]].setting == "bluetooth";
        let due = open && !self.pending && time - self.polled > 2.0;
        if due {
            self.polled = time;
            self.pending = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Event::Objects(objects(&tx)));
            });
        }
        self.open = open;
        self.looked &= open && self.powered;
        let look = open && !self.looked && self.powered && self.job.is_empty();
        if look {
            self.looked = true;
            self.scanning = Some(time + SCAN);
            self.dirty = true;
            run(&self.tx, "scan", &self.adapter, "");
        }
        let over = self.scanning.is_some_and(|t| !open || time > t);
        if over {
            self.scanning = None;
            self.dirty = true;
            run(&self.tx, "stop", &self.adapter, "");
        }
        while let Ok(event) = self.rx.try_recv() {
            self.dirty = true;
            if let Event::Objects(found) = event {
                self.pending = false;
                self.ready = true;
                self.adapter.clear();
                self.powered = false;
                self.devices.clear();
                for (path, ifaces) in found.unwrap_or_default() {
                    if let Some(a) = ifaces.get("org.bluez.Adapter1") {
                        self.adapter = path.to_string();
                        self.powered = a.get("Powered").and_then(|v| v.downcast_ref().ok()).unwrap_or(false);
                        self.blocked = a.get("PowerState").and_then(|v| v.downcast_ref::<&str>().ok()) == Some("off-blocked");
                    }
                    let Some(d) = ifaces.get("org.bluez.Device1") else {
                        continue;
                    };
                    let text = |k: &str| d.get(k).and_then(|v| v.downcast_ref::<String>().ok()).unwrap_or_default();
                    let flag = |k: &str| d.get(k).and_then(|v| v.downcast_ref::<bool>().ok()).unwrap_or(false);
                    let battery = ifaces.get("org.bluez.Battery1").and_then(|b| b.get("Percentage")).and_then(|v| v.downcast_ref().ok());
                    let device = Device { path: path.to_string(), name: text("Alias"), icon: text("Icon"), paired: flag("Paired"), connected: flag("Connected"), battery };
                    let useful = d.contains_key("Name") && ["", "audio", "input"].contains(&device.icon.split('-').next().unwrap_or(""));
                    if device.paired || useful {
                        self.devices.push(device);
                    }
                }
                self.devices.sort_by_key(|d| (!d.connected, !d.paired, d.icon.is_empty(), d.name.to_lowercase(), d.path.clone()));
                continue;
            }
            if let Event::Cancel = event {
                self.prompt = None;
                self.entry = None;
                continue;
            }
            if let Event::Ask(kind, path, code, reply) = event {
                let name = self.devices.iter().find(|d| d.path == path).map_or(self.busy.clone(), |d| d.name.clone());
                let typed = kind == "pin" || kind == "passkey";
                self.entry = typed.then(|| keyboard::Keyboard::new(&format!("Code for {name}"), "", false, keyboard::DIGITS));
                self.prompt = Some((kind, path, code, reply));
                continue;
            }
            let Event::Done(job, path, error) = event else {
                continue;
            };
            self.polled = -10.0;
            let ours = job == self.job;
            if ours {
                self.job = "";
            }
            if job == "pair" {
                self.prompt = None;
                self.entry = None;
            }
            let joined = job == "pair" || job == "connect";
            let audio = self.devices.iter().any(|d| d.path == path && d.icon.starts_with("audio"));
            if joined && audio && error.is_none() {
                std::thread::spawn(|| std::process::Command::new("wpctl").arg("clear-default").status());
            }
            let Some(error) = error.filter(|_| ours) else {
                continue;
            };
            eprintln!("bluetooth {job} failed: {error}");
            let has = |words: &[&str]| words.iter().any(|w| error.contains(w));
            self.note = format!("Could not {job} {}", self.busy);
            if job == "on" || job == "off" {
                self.note = format!("Could not turn Bluetooth {job}");
            }
            if joined && has(&["page-timeout", "ConnectionAttemptFailed", "Host is down", "abort-by-local", "NoReply", "timed out", "UnknownObject"]) {
                self.note = format!("{} did not answer, is it on?", self.busy);
            }
            if joined && has(&["Authentication"]) {
                self.note = format!("Pairing with {} failed", self.busy);
            }
            if joined && has(&["key-missing"]) {
                self.note = format!("{} forgot this device, forget it and pair again", self.busy);
            }
            if joined && has(&["profile-unavailable"]) {
                self.note = format!("{} has nothing this device can use", self.busy);
            }
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let mut menu = vec![];
        let row = |name: &str, info: &str, icon: &str, setting: &str, key: &str| Item { name: name.into(), info: info.into(), icon: icon.into(), setting: setting.into(), key: key.into(), ..Default::default() };
        let mut state = ("Bluetooth", "Checking", "");
        if self.ready {
            state = ("No Bluetooth device", "No Bluetooth hardware was found", "");
        }
        if !self.adapter.is_empty() {
            state = ("Bluetooth", if self.powered { "On" } else { "Off" }, if self.powered { "bt-off" } else { "bt-on" });
        }
        if !self.adapter.is_empty() && self.blocked {
            state = ("Bluetooth is blocked", "Another setting keeps the radio off", "");
        }
        if self.job == "on" {
            state.1 = "Turning on";
        }
        if self.job == "off" {
            state.1 = "Turning off";
        }
        menu.push(row(state.0, state.1, "bluetooth", state.2, "power"));
        for d in self.devices.iter().filter(|_| self.powered) {
            let mut kind = ("bluetooth", "Bluetooth device");
            if d.icon.starts_with("audio") {
                kind = ("headphones", "Headphones or speaker");
            }
            if d.icon.starts_with("input") {
                kind = ("bluetooth", "Keyboard or mouse");
            }
            if d.icon == "input-gaming" {
                kind = ("pad", "Controller");
            }
            let mut info = kind.1.to_string();
            let mut sub = vec![row("Pair", "Pair and connect", "bluetooth", "bt-pair", &d.path)];
            if d.paired {
                info = format!("Paired  {}", kind.1);
                sub = vec![row("Connect", "", "bluetooth", "bt-connect", &d.path)];
            }
            if d.connected {
                info = format!("Connected  {}", kind.1);
                sub = vec![row("Disconnect", "", "close", "bt-disconnect", &d.path)];
            }
            if d.paired {
                sub.push(row("Forget", "Remove the pairing", "close", "bt-forget", &d.path));
            }
            if let Some(b) = d.battery.filter(|_| d.connected) {
                info = format!("{info}  Battery {b}%");
            }
            menu.push(Item { items: sub, ..row(&d.name, &info, kind.0, "device", &d.path) });
        }
        if self.powered {
            let info = if self.scanning.is_some() { "Searching" } else { "Look for devices in pairing mode" };
            menu.push(row("Search again", info, "restart", "bt-scan", ""));
        }
        let keep = open.then(|| list(cats, cat, path, 1)[path[1]].key.clone());
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "bluetooth") {
            item.items = menu.clone();
        }
        if let Some(k) = keep {
            let found = menu.iter().position(|i| i.key == k);
            let at = found.unwrap_or(path[1].min(menu.len() - 1));
            if at != path[1] {
                pos[1] = at as f32;
            }
            path[1] = at;
            let gone = found.is_none() || menu[at].items.is_empty();
            if gone {
                path.truncate(2);
                pos.truncate(2);
            }
            if path.len() > 2 {
                path[2] = path[2].min(menu[at].items.len() - 1);
            }
        }
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, time: f32, ease: f32, deep: f32) {
        if self.open {
            let names: Vec<&str> = self.devices.iter().filter(|d| d.connected).map(|d| d.name.as_str()).collect();
            let dots = ".".repeat((time * 2.0) as usize % 4);
            let mut line = String::from("Not connected");
            if !names.is_empty() {
                line = format!("Connected to {}", names.join(", "));
            }
            for (job, verb) in [("pair", "Pairing with"), ("connect", "Connecting to"), ("disconnect", "Disconnecting"), ("forget", "Forgetting")] {
                if self.job == job {
                    line = format!("{verb} {}{dots}", self.busy);
                }
            }
            if !self.powered {
                line.clear();
            }
            let w = gfx::text(v, a, &line, vw - 20.0, 52.0, 1, 0.9, [1.0, 1.0, 1.0, 0.7 * deep], 1.0);
            let gap = if line.is_empty() { 0.0 } else { 18.0 };
            gfx::text(v, a, &self.note, vw - 20.0 - gap - w, 52.0, 1, 0.9, [WARN[0], WARN[1], WARN[2], deep], 1.0);
        }
        if let Some(k) = self.entry.as_mut() {
            k.draw(v, a, vw, time, ease);
            return;
        }
        if let Some((kind, path, code, _)) = &self.prompt {
            let name = self.devices.iter().find(|d| d.path == *path).map_or(self.busy.as_str(), |d| d.name.as_str());
            let mut title = format!("Pair with {name}?");
            let mut hint: &[(&str, &str)] = &[("cross", "Pair"), ("circle", "Cancel")];
            if !code.is_empty() {
                title = format!("Does {name} show this code?");
                hint = &[("cross", "Yes"), ("circle", "No")];
            }
            if *kind == "show" {
                title = format!("Type this code on {name}");
                hint = &[("circle", "Cancel")];
            }
            let solid = a.icons["solid"].0;
            let cx = vw / 2.0;
            gfx::quad(v, [0.0, 0.0, vw, 480.0], solid, [0.0, 0.0, 0.0, 0.55]);
            gfx::panel(v, a, [cx - 230.0, 140.0, 460.0, 200.0], 20.0, 1.0);
            gfx::text(v, a, &title, cx, 180.0, 1, 1.0, [1.0, 1.0, 1.0, 0.85], 0.5);
            gfx::text(v, a, code, cx, 240.0, 0, 1.3, [1.0; 4], 0.5);
            gfx::hints(v, a, hint, cx, 306.0, 1.0);
        }
    }
}
