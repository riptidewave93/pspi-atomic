use crate::{DAYS, Item, MONTHS, Settings, gfx, list, local_time};
use std::sync::mpsc::{Receiver, Sender};

type Job = (&'static str, std::io::Result<std::process::Output>);

const ORDERS: [(&str, &str, [usize; 3]); 3] = [
    ("dmy", "Day, month, year", [2, 1, 0]),
    ("mdy", "Month, day, year", [1, 2, 0]),
    ("ymd", "Year, month, day", [0, 1, 2]),
];
const ZONES: [(&str, &str, &str); 57] = [
    ("-11:00 SST", "American Samoa", "Pacific/Pago_Pago"),
    ("-10:00 HST", "Hawaii", "Pacific/Honolulu"),
    ("-9:00 AKST", "Alaska", "America/Anchorage"),
    ("-8:00 PST", "Los Angeles, Seattle, Vancouver", "America/Los_Angeles"),
    ("-7:00 MST", "Denver, Salt Lake City, Calgary", "America/Denver"),
    ("-7:00 MST", "Arizona, no daylight saving", "America/Phoenix"),
    ("-6:00 CST", "Chicago, Dallas, Winnipeg", "America/Chicago"),
    ("-6:00 CST", "Mexico City, no daylight saving", "America/Mexico_City"),
    ("-5:00 EST", "New York, Miami, Toronto", "America/New_York"),
    ("-5:00 COT", "Bogota, Lima", "America/Bogota"),
    ("-4:00 AST", "Halifax, Bermuda", "America/Halifax"),
    ("-4:00 AST", "Puerto Rico, no daylight saving", "America/Puerto_Rico"),
    ("-4:00 CLT", "Santiago", "America/Santiago"),
    ("-3:30 NST", "Newfoundland", "America/St_Johns"),
    ("-3:00 BRT", "Sao Paulo, Buenos Aires", "America/Sao_Paulo"),
    ("-2:00 FNT", "Fernando de Noronha", "America/Noronha"),
    ("-1:00 AZOT", "Azores", "Atlantic/Azores"),
    ("-1:00 CVT", "Cape Verde", "Atlantic/Cape_Verde"),
    ("+0:00 UTC", "Coordinated universal time", "UTC"),
    ("+0:00 GMT", "London, Dublin, Lisbon", "Europe/London"),
    ("+0:00 GMT", "Accra, Reykjavik, no daylight saving", "Africa/Abidjan"),
    ("+1:00 CET", "Berlin, Paris, Rome, Madrid", "Europe/Berlin"),
    ("+1:00 WAT", "Lagos", "Africa/Lagos"),
    ("+2:00 EET", "Athens, Helsinki, Kyiv", "Europe/Athens"),
    ("+2:00 EET", "Cairo", "Africa/Cairo"),
    ("+2:00 IST", "Jerusalem", "Asia/Jerusalem"),
    ("+2:00 SAST", "Johannesburg", "Africa/Johannesburg"),
    ("+3:00 MSK", "Moscow", "Europe/Moscow"),
    ("+3:00 TRT", "Istanbul", "Europe/Istanbul"),
    ("+3:00 AST", "Riyadh, Baghdad", "Asia/Riyadh"),
    ("+3:00 EAT", "Nairobi", "Africa/Nairobi"),
    ("+3:30 IRST", "Tehran", "Asia/Tehran"),
    ("+4:00 GST", "Dubai", "Asia/Dubai"),
    ("+4:30 AFT", "Kabul", "Asia/Kabul"),
    ("+5:00 PKT", "Karachi", "Asia/Karachi"),
    ("+5:30 IST", "India", "Asia/Kolkata"),
    ("+5:45 NPT", "Kathmandu", "Asia/Kathmandu"),
    ("+6:00 BST", "Dhaka", "Asia/Dhaka"),
    ("+6:30 MMT", "Yangon", "Asia/Yangon"),
    ("+7:00 ICT", "Bangkok, Hanoi", "Asia/Bangkok"),
    ("+7:00 WIB", "Jakarta", "Asia/Jakarta"),
    ("+8:00 CST", "Beijing, Shanghai", "Asia/Shanghai"),
    ("+8:00 SGT", "Singapore", "Asia/Singapore"),
    ("+8:00 AWST", "Perth", "Australia/Perth"),
    ("+9:00 JST", "Tokyo", "Asia/Tokyo"),
    ("+9:00 KST", "Seoul", "Asia/Seoul"),
    ("+9:30 ACST", "Adelaide", "Australia/Adelaide"),
    ("+9:30 ACST", "Darwin, no daylight saving", "Australia/Darwin"),
    ("+10:00 AEST", "Sydney, Melbourne", "Australia/Sydney"),
    ("+10:00 AEST", "Brisbane, no daylight saving", "Australia/Brisbane"),
    ("+10:30 LHST", "Lord Howe Island", "Australia/Lord_Howe"),
    ("+11:00 SBT", "Solomon Islands", "Pacific/Guadalcanal"),
    ("+12:00 NZST", "Auckland", "Pacific/Auckland"),
    ("+12:00 FJT", "Fiji", "Pacific/Fiji"),
    ("+12:45 CHAST", "Chatham Islands", "Pacific/Chatham"),
    ("+13:00 TOT", "Tonga", "Pacific/Tongatapu"),
    ("+14:00 LINT", "Line Islands", "Pacific/Kiritimati"),
];
const YEARS: (i32, i32) = (2026, 2099);
const FIELDS: [(&str, f32); 6] = [("Year", 92.0), ("Month", 78.0), ("Day", 66.0), ("Hour", 66.0), ("Minute", 66.0), ("", 74.0)];

pub struct DateTime {
    tx: Sender<Job>,
    rx: Receiver<Job>,
    zone: String,
    want: String,
    ntp: Option<bool>,
    synced: bool,
    ready: bool,
    job: &'static str,
    failed: &'static str,
    pending: bool,
    polled: f32,
    edit: Option<[i32; 5]>,
    field: usize,
    fade: f32,
    dirty: bool,
}

fn run(tx: &Sender<Job>, verb: &'static str, arg: Option<String>) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = std::process::Command::new("timedatectl").args(["--no-ask-password", verb]).args(arg).output();
        let _ = tx.send((verb, out));
    });
}

fn order(settings: &Settings) -> usize {
    ORDERS.iter().position(|o| Some(o.0) == settings.date_order.as_deref()).unwrap_or(0)
}

fn fields(settings: &Settings) -> Vec<usize> {
    let mut fields = ORDERS[order(settings)].2.to_vec();
    fields.extend([3, 4]);
    if settings.clock_12h == Some(true) {
        fields.push(5);
    }
    fields
}

pub fn format(settings: &Settings, tm: &libc::tm) -> (String, String) {
    let mut clock = format!("{}:{:02}", tm.tm_hour, tm.tm_min);
    if settings.clock_12h == Some(true) {
        clock = format!("{}:{:02} {}", (tm.tm_hour + 11) % 12 + 1, tm.tm_min, if tm.tm_hour < 12 { "AM" } else { "PM" });
    }
    let at = order(settings);
    let numeric = settings.date_numeric == Some(true);
    let year = settings.date_year == Some(true);
    let mut parts = [(tm.tm_year + 1900).to_string(), MONTHS[tm.tm_mon as usize % 12].to_string(), tm.tm_mday.to_string()];
    let mut join = " ";
    if numeric {
        parts[1] = format!("{:02}", tm.tm_mon + 1);
        parts[2] = format!("{:02}", tm.tm_mday);
        join = if ORDERS[at].0 == "ymd" { "-" } else { "/" };
    }
    if !numeric && year && ORDERS[at].0 == "mdy" {
        parts[2].push(',');
    }
    let shown: Vec<&str> = ORDERS[at].2.iter().filter(|p| year || **p > 0).map(|p| parts[*p].as_str()).collect();
    (clock, format!("{} {}", DAYS[tm.tm_wday as usize % 7], shown.join(join)))
}

impl DateTime {
    pub fn new() -> DateTime {
        let (tx, rx) = std::sync::mpsc::channel();
        DateTime { tx, rx, zone: String::new(), want: String::new(), ntp: None, synced: false, ready: false, job: "", failed: "", pending: false, polled: -10.0, edit: None, field: 0, fade: 0.0, dirty: true }
    }

    pub fn start(&self, item: &Item) -> Option<usize> {
        item.items.iter().position(|i| item.setting == "zones" && i.key == self.zone)
    }

    pub fn key(&mut self, item: Option<&Item>, key: char, settings: &mut Settings, save: &mut bool, path: &mut Vec<usize>, pos: &mut Vec<f32>) -> bool {
        if let Some(t) = self.edit.as_mut() {
            let fields = fields(settings);
            let field = fields[self.field];
            let turn = key == 'u' || key == 'd';
            let step = if key == 'u' { 1 } else { -1 };
            if key == 'l' {
                self.field = self.field.saturating_sub(1);
            }
            if key == 'r' {
                self.field = (self.field + 1).min(fields.len() - 1);
            }
            if turn && field == 0 {
                t[0] = (t[0] + step).clamp(YEARS.0, YEARS.1);
            }
            if turn && field == 1 {
                t[1] = (t[1] - 1 + step).rem_euclid(12) + 1;
            }
            let leap = t[0] % 4 == 0;
            let mut days = 30 + (t[1] + t[1] / 8) % 2;
            if t[1] == 2 {
                days = 28 + leap as i32;
            }
            if turn && field == 2 {
                t[2] = (t[2] - 1 + step).rem_euclid(days) + 1;
            }
            t[2] = t[2].min(days);
            if turn && field == 3 {
                t[3] = (t[3] + step).rem_euclid(24);
            }
            if turn && field == 4 {
                t[4] = (t[4] + step).rem_euclid(60);
            }
            if turn && field == 5 {
                t[3] = (t[3] + 12) % 24;
            }
            if key == 'a' {
                self.job = "set-time";
                run(&self.tx, self.job, Some(format!("{}-{:02}-{:02} {:02}:{:02}:00", t[0], t[1], t[2], t[3], t[4])));
            }
            if key == 'a' || key == 'b' {
                self.edit = None;
                self.dirty = true;
            }
            return true;
        }
        let act = item.filter(|_| key == 'a').map_or("", |i| i.setting.as_str());
        let idle = self.job.is_empty();
        let toggle = act == "ntp" && idle && self.ntp.is_some();
        let edit = act == "settime" && idle && self.ntp == Some(false);
        let zone = act == "zone" && idle;
        if toggle || edit || zone {
            self.failed = "";
        }
        if toggle {
            self.job = "set-ntp";
            run(&self.tx, self.job, Some((self.ntp == Some(false)).to_string()));
        }
        if edit {
            let tm = local_time();
            self.edit = Some([(tm.tm_year + 1900).clamp(YEARS.0, YEARS.1), tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min]);
            self.field = 0;
            self.fade = 0.0;
        }
        if zone {
            self.want = item.map_or(String::new(), |i| i.key.clone());
            self.job = "set-timezone";
            run(&self.tx, self.job, Some(self.want.clone()));
            path.truncate(2);
            pos.truncate(2);
        }
        if act == "clock" {
            settings.clock_12h = Some(settings.clock_12h != Some(true));
        }
        if act == "month" {
            settings.date_numeric = Some(settings.date_numeric != Some(true));
        }
        if act == "order" {
            settings.date_order = Some(ORDERS[(order(settings) + 1) % 3].0.into());
        }
        if act == "year" {
            settings.date_year = Some(settings.date_year != Some(true));
        }
        let format = ["clock", "month", "order", "year"].contains(&act);
        *save |= format;
        self.dirty |= toggle || zone || format;
        toggle || edit || zone || format
    }

    pub fn update(&mut self, cats: &mut [Item], cat: usize, path: &[usize], time: f32, settings: &Settings) {
        let open = path.len() > 1 && list(cats, cat, path, 0)[path[0]].setting == "datetime";
        if open && !self.pending && time - self.polled > 3.0 {
            self.polled = time;
            self.pending = true;
            run(&self.tx, "show", None);
        }
        while let Ok((verb, out)) = self.rx.try_recv() {
            self.dirty = true;
            let ok = out.as_ref().is_ok_and(|o| o.status.success());
            if verb == "show" {
                let stdout = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
                let field = |k: &str| stdout.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or_default();
                self.pending = false;
                self.ready = true;
                self.ntp = (ok && field("CanNTP") == "yes").then(|| field("NTP") == "yes");
                self.synced = field("NTPSynchronized") == "yes";
                self.zone = field("Timezone").into();
            }
            if verb != "show" {
                self.failed = if ok { "" } else { verb };
                self.job = "";
                self.polled = -10.0;
            }
        }
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let row = |name: &str, info: &str, icon: &str, setting: &str| Item { name: name.into(), info: info.into(), icon: icon.into(), setting: setting.into(), ..Default::default() };
        let unknown = if self.ready { "Not available" } else { "Checking" };
        let mut network = unknown;
        let mut set = unknown;
        if self.ntp == Some(true) {
            network = if self.synced { "On, the clock is in sync" } else { "On, waiting for the network" };
            set = "Set by the network, turn Network Time off to change it";
        }
        if self.ntp == Some(false) {
            network = "Off";
            set = "Opens the editor";
        }
        if self.job == "set-ntp" {
            network = if self.ntp == Some(true) { "Turning off" } else { "Turning on" };
        }
        if self.job == "set-time" {
            set = "Setting the clock";
        }
        if self.failed == "set-ntp" {
            network = "Could not change it";
        }
        if self.failed == "set-time" {
            set = "Could not set the clock";
        }
        let label = |key: &str| ZONES.iter().find(|z| z.2 == key).map_or(key.replace('_', " "), |z| format!("{}, {}", z.0, z.1.split(',').next().unwrap()));
        let mut zone = label(&self.zone);
        if zone.is_empty() {
            zone = unknown.into();
        }
        if self.job == "set-timezone" {
            zone = format!("Changing to {}", label(&self.want));
        }
        if self.failed == "set-timezone" {
            zone = format!("Could not change to {}", label(&self.want));
        }
        let zones = ZONES.iter().map(|z| Item { key: z.2.into(), ..row(&label(z.2), if z.2 == self.zone { "In use" } else { z.1 }, "clock", "zone") }).collect();
        let mut menu = vec![
            row("Network Time", network, "wifi", "ntp"),
            row("Set Date and Time", set, "clock", "settime"),
            Item { items: zones, ..row("Timezone", &zone, "moon", "zones") },
            row("Clock", if settings.clock_12h == Some(true) { "12 hour" } else { "24 hour" }, "clock", "clock"),
            row("Date Format", "How the top bar shows the date", "gear", "format"),
        ];
        menu[4].items = vec![
            row("Month", if settings.date_numeric == Some(true) { "Number" } else { "Name" }, "gear", "month"),
            row("Order", ORDERS[order(settings)].1, "gear", "order"),
            row("Year", if settings.date_year == Some(true) { "Shown" } else { "Hidden" }, "gear", "year"),
        ];
        for item in cats.iter_mut().flat_map(|c| c.items.iter_mut()).filter(|i| i.setting == "datetime") {
            item.items = menu.clone();
        }
    }

    pub fn draw(&mut self, v: &mut Vec<f32>, a: &gfx::Atlas, vw: f32, ease: f32, settings: &Settings) {
        let Some(t) = self.edit else { return };
        self.fade += (1.0 - self.fade) * ease;
        let k = self.fade;
        let white = |alpha: f32| [1.0, 1.0, 1.0, alpha * k];
        let solid = a.icons["solid"].0;
        let fields = fields(settings);
        let width = fields.iter().map(|f| FIELDS[*f].1 + 10.0).sum::<f32>() + 14.0;
        let mut x = (vw - width) / 2.0;
        gfx::quad(v, [0.0, 0.0, vw, 480.0], solid, [0.0, 0.0, 0.0, 0.55 * k]);
        gfx::panel(v, a, [x - 26.0, 118.0, width + 52.0, 250.0], 20.0, k);
        gfx::text(v, a, "Set Date and Time", vw / 2.0, 146.0, 1, 1.05, white(0.9), 0.5);
        let mut month = MONTHS[t[1] as usize - 1].to_string();
        if settings.date_numeric == Some(true) {
            month = format!("{:02}", t[1]);
        }
        let mut hour = format!("{:02}", t[3]);
        if settings.clock_12h == Some(true) {
            hour = ((t[3] + 11) % 12 + 1).to_string();
        }
        let half = if t[3] < 12 { "AM" } else { "PM" };
        let values = [t[0].to_string(), month, t[2].to_string(), hour, format!("{:02}", t[4]), half.into()];
        for (i, f) in fields.iter().enumerate() {
            let (label, w) = FIELDS[*f];
            let on = i == self.field;
            if i == 3 {
                x += 24.0;
            }
            let c = x + w / 2.0;
            gfx::text(v, a, label, c, 184.0, 1, 0.8, white(if on { 0.9 } else { 0.5 }), 0.5);
            gfx::rounded(v, a, [x, 222.0, w, 56.0], 10.0, if on { gfx::accent(a, k) } else { white(0.08) });
            gfx::text(v, a, &values[*f], c, 250.0, 0, 0.8, white(if on { 1.0 } else { 0.7 }), 0.5);
            for step in (0..8).filter(|_| on) {
                let s = step as f32;
                gfx::quad(v, [c - s - 1.0, 206.0 + s, 2.0 * s + 2.0, 1.0], solid, white(0.9));
                gfx::quad(v, [c - s - 1.0, 293.0 - s, 2.0 * s + 2.0, 1.0], solid, white(0.9));
            }
            x += w + 10.0;
        }
        gfx::text(v, a, "Left and right pick, up and down change", vw / 2.0, 322.0, 1, 0.85, white(0.6), 0.5);
        gfx::hints(v, a, &[("cross", "Set"), ("circle", "Cancel")], vw / 2.0, 346.0, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones() {
        for (name, _, zone) in ZONES {
            let offset = |day: &str| {
                let out = std::process::Command::new("date").env("TZ", format!(":/usr/share/zoneinfo/{zone}")).args(["-d", day, "+%:z"]).output().unwrap();
                String::from_utf8(out.stdout).unwrap().trim().to_string()
            };
            assert!(std::path::Path::new(&format!("/usr/share/zoneinfo/{zone}")).exists(), "{zone}");
            let shown = name.split(' ').next().unwrap().replace('+', "+0").replace('-', "-0");
            let want = if shown.len() > 6 { shown.replacen('0', "", 1) } else { shown };
            assert!([offset("2027-01-15"), offset("2027-07-15")].contains(&want), "{zone} {want}");
        }
    }

    #[test]
    fn formats() {
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_wday, tm.tm_min) = (128, 1, 5, 6, 7);
        for (hour, day, night) in [(0, "0:07", "12:07 AM"), (9, "9:07", "9:07 AM"), (12, "12:07", "12:07 PM"), (23, "23:07", "11:07 PM")] {
            tm.tm_hour = hour;
            assert_eq!(format(&Settings::default(), &tm).0, day);
            assert_eq!(format(&Settings { clock_12h: Some(true), ..Default::default() }, &tm).0, night);
        }
        assert_eq!(format(&Settings::default(), &tm).1, "Sat 5 Feb");
        for (order, numeric, year, want) in [
            ("dmy", false, false, "Sat 5 Feb"),
            ("dmy", false, true, "Sat 5 Feb 2028"),
            ("dmy", true, false, "Sat 05/02"),
            ("dmy", true, true, "Sat 05/02/2028"),
            ("mdy", false, false, "Sat Feb 5"),
            ("mdy", false, true, "Sat Feb 5, 2028"),
            ("mdy", true, false, "Sat 02/05"),
            ("mdy", true, true, "Sat 02/05/2028"),
            ("ymd", false, false, "Sat Feb 5"),
            ("ymd", false, true, "Sat 2028 Feb 5"),
            ("ymd", true, false, "Sat 02-05"),
            ("ymd", true, true, "Sat 2028-02-05"),
        ] {
            let settings = Settings { date_order: Some(order.into()), date_numeric: Some(numeric), date_year: Some(year), ..Default::default() };
            assert_eq!(format(&settings, &tm).1, want);
        }
    }
}
