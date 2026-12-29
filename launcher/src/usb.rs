use crate::{Item, gfx};
use std::sync::mpsc::{Receiver, Sender};

type Job = (&'static str, std::io::Result<std::process::Output>);

const UNIT: &str = "pspi-usb-storage.service";
const GADGET: &str = "/sys/kernel/config/usb_gadget/pspi";

pub struct Usb {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    pub active: bool,
    host: bool,
    job: &'static str,
    note: String,
    io: String,
    busy: bool,
    polled: f32,
    fade: f32,
    dirty: bool,
}

fn systemctl(tx: &Sender<Job>, verb: &'static str) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = std::process::Command::new("systemctl").args([verb, UNIT]).output();
        let _ = tx.send((verb, out));
    });
}

impl Usb {
    pub fn new() -> Usb {
        let (tx, rx) = std::sync::mpsc::channel();
        Usb { tx, rx, active: false, host: false, job: "", note: String::new(), io: String::new(), busy: false, polled: -10.0, fade: 0.0, dirty: true }
    }

    pub fn key(&mut self, item: Option<&Item>, key: char) -> bool {
        let blocked = self.active || !self.job.is_empty();
        let leave = self.active && self.job.is_empty() && key == 'a';
        let enter = !blocked && key == 'a' && item.is_some_and(|i| i.setting == "usb");
        if leave {
            self.job = "stop";
            systemctl(&self.tx, "stop");
        }
        if enter {
            self.job = "start";
            self.note.clear();
            systemctl(&self.tx, "start");
        }
        blocked || enter
    }

    pub fn update(&mut self, cats: &mut [Item], time: f32) -> bool {
        while let Ok((verb, out)) = self.rx.try_recv() {
            self.job = "";
            self.polled = -10.0;
            self.dirty = true;
            let ok = out.as_ref().is_ok_and(|o| o.status.success());
            if !ok && verb == "start" {
                self.note = "Could not switch, the data partition may be in use".into();
            }
        }
        let mut back = false;
        if time - self.polled > 1.0 {
            self.polled = time;
            let root = std::env::var("PSPI_ROOT").unwrap_or_default();
            let read = |f: &str| std::fs::read_to_string(format!("{root}{f}")).unwrap_or_default().trim().to_string();
            let udc = read(&format!("{GADGET}/UDC"));
            let was = self.active;
            self.active = !udc.is_empty();
            self.host = self.active && read(&format!("/sys/class/udc/{udc}/state")) == "configured";
            let file = read(&format!("{GADGET}/functions/mass_storage.0/lun.0/file"));
            let ejected = self.active && self.job.is_empty() && file.is_empty();
            if ejected {
                self.job = "eject";
                systemctl(&self.tx, "stop");
            }
            let name = file.rsplit('/').next().unwrap_or_default();
            let io = read(&format!("/sys/class/block/{name}/stat"));
            self.busy = self.host && !self.io.is_empty() && io != self.io;
            self.io = io;
            back = was && !self.active;
            self.dirty |= was != self.active;
        }
        if self.dirty {
            self.dirty = false;
            let mut info = "Copy files from a computer".to_string();
            if !self.note.is_empty() {
                info = self.note.clone();
            }
            for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "usb") {
                item.info = info.clone();
            }
        }
        back
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, time: f32, ease: f32, base: [f32; 3]) {
        let shown = self.active || !self.job.is_empty();
        self.fade += (if shown { 1.0 } else { 0.0 } - self.fade) * ease;
        if self.fade < 0.01 {
            return;
        }
        let k = self.fade;
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha * k];
        let accent = |alpha: f32| [base[0] * 0.8 + 0.2, base[1] * 0.8 + 0.2, base[2] * 0.8 + 0.2, alpha * k];
        let pulse = 0.8 + 0.2 * (time * 2.2).sin();
        let solid = a.icons["solid"].0;
        let cx = vw / 2.0;
        let rise = (1.0 - k) * 12.0;
        let mut icon = "usb";
        let mut title = "Connect to a computer";
        let mut lines = ["Plug the USB cable into a computer", "The drive opens there as PSPI"];
        let mut hint = true;
        let mut bar = false;
        let mut dot = false;
        let mut glow = 0.28 * pulse;
        if self.host {
            icon = "screen";
            title = "Connected to a computer";
            lines = ["The PSPI drive is open on the computer", "Eject it there before you stop sharing"];
            dot = true;
            glow = 0.0;
        }
        if self.busy {
            title = "Transferring files";
            lines = ["Keep the cable in until the copy ends", ""];
            bar = true;
        }
        if self.job == "start" {
            icon = "folder";
            title = "Preparing the drive";
            lines = ["Closing the data partition", "Games pause while the drive is shared"];
        }
        if self.job == "eject" {
            title = "Drive ejected";
        }
        if self.job == "stop" {
            title = "Stopping USB storage";
        }
        if self.job == "eject" || self.job == "stop" {
            icon = "restart";
            lines = ["Checking the drive before games return", ""];
        }
        if !self.job.is_empty() {
            hint = false;
            bar = true;
            dot = false;
            glow = 0.0;
        }
        gfx::quad(v, [0.0, 0.0, vw, 480.0], solid, [0.0, 0.0, 0.0, 0.55 * k]);
        gfx::panel(v, a, [cx - 204.0, 116.0 + rise, 408.0, 248.0], 20.0, k);
        gfx::icon(v, a, "round", cx, 176.0 + rise, 72.0, accent(0.24), 0.0);
        gfx::icon(v, a, icon, cx, 176.0 + rise, 38.0, white(1.0), glow * k);
        if dot {
            gfx::icon(v, a, "round", cx + 26.0, 201.0 + rise, 16.0, [0.055, 0.063, 0.082, k], 0.0);
            gfx::icon(v, a, "round", cx + 26.0, 201.0 + rise, 11.0, accent(pulse), 0.0);
        }
        gfx::text(v, a, title, cx, 240.0 + rise, 0, 0.72, white(0.95), 0.5);
        gfx::text(v, a, lines[0], cx, 270.0 + rise, 1, 0.9, white(0.64), 0.5);
        gfx::text(v, a, lines[1], cx, 292.0 + rise, 1, 0.9, white(0.64), 0.5);
        if bar {
            let t = (time / 1.6).fract();
            let start = (t * 264.0 - 64.0).clamp(0.0, 200.0);
            let end = (t * 264.0).clamp(0.0, 200.0);
            gfx::quad(v, [cx - 100.0, 310.0 + rise, 200.0, 6.0], solid, white(0.16));
            gfx::quad(v, [cx - 100.0 + start, 310.0 + rise, end - start, 6.0], solid, accent(1.0));
        }
        if hint {
            gfx::hints(v, a, &[("cross", "Stop sharing")], cx, 344.0 + rise, k);
        }
    }
}
