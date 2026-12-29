use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use std::collections::{BTreeMap, HashMap};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

const FIELDS: usize = 12;
const EXTENSIONS: [&str; 7] = ["mp3", "m4a", "aac", "flac", "ogg", "opus", "wav"];

#[derive(Clone, Default, PartialEq)]
pub struct Track {
    pub path: String,
    size: u64,
    changed: i64,
    pub added: i64,
    pub title: String,
    pub artist: String,
    pub owner: String,
    pub album: String,
    pub year: String,
    disc: u32,
    number: u32,
    pub length: u32,
}

pub struct Album {
    pub name: String,
    pub artist: String,
    pub year: String,
    pub tracks: Vec<usize>,
}

#[derive(Default)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<(String, Vec<usize>)>,
    plain: Vec<String>,
}

pub fn cover(path: &str, size: u32) -> Option<image::RgbImage> {
    let names = ["cover.jpg", "folder.jpg", "front.jpg", "cover.png", "folder.png", "front.png"];
    let beside = names.iter().find_map(|n| image::open(Path::new(folder(path)).join(n)).ok());
    let inside = || {
        let file = Probe::open(path).ok()?.guess_file_type().ok()?.read().ok()?;
        let tag = file.primary_tag().or(file.first_tag())?;
        image::load_from_memory(tag.pictures().first()?.data()).ok()
    };
    Some(beside.or_else(inside)?.resize_to_fill(size, size, image::imageops::FilterType::Triangle).to_rgb8())
}

pub fn plain(s: &str) -> String {
    deunicode::deunicode(s).to_lowercase()
}

impl Library {
    pub fn new(mut tracks: Vec<Track>) -> Library {
        tracks.sort_by_cached_key(|t| (plain(&t.title), t.path.clone()));
        let mut groups: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (i, t) in tracks.iter().enumerate() {
            let owner = if t.owner.is_empty() { folder(&t.path) } else { t.owner.as_str() };
            groups.entry((t.album.clone(), owner.into())).or_default().push(i);
        }
        let mut albums: Vec<Album> = groups
            .into_iter()
            .map(|((name, _), mut list)| {
                list.sort_by_key(|&i| (tracks[i].disc, tracks[i].number, tracks[i].path.clone()));
                let first = &tracks[list[0]];
                let mixed = first.owner.is_empty() && list.iter().any(|&i| tracks[i].artist != first.artist);
                let single = if first.owner.is_empty() { &first.artist } else { &first.owner };
                Album { name, artist: if mixed { "Various artists".into() } else { single.clone() }, year: first.year.clone(), tracks: list }
            })
            .collect();
        albums.sort_by_cached_key(|a| (plain(&a.name), plain(&a.artist)));
        let mut names: BTreeMap<String, (String, Vec<usize>)> = BTreeMap::new();
        for (i, a) in albums.iter().enumerate() {
            names.entry(plain(&a.artist)).or_insert((a.artist.clone(), vec![])).1.push(i);
        }
        let plain = tracks.iter().map(|t| plain(&format!("{} {} {}", t.title, t.artist, t.album))).collect();
        Library { artists: names.into_values().collect(), tracks, albums, plain }
    }

    pub fn search(&self, text: &str) -> Vec<usize> {
        let text = plain(text);
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut found: Vec<usize> = (0..self.tracks.len()).filter(|&i| !words.is_empty() && words.iter().all(|w| self.plain[i].contains(w))).collect();
        found.sort_by_key(|&i| !self.plain[i].starts_with(&text));
        found
    }
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |p| p.0)
}

pub fn file(name: &str) -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(std::env::var("XDG_CACHE_HOME").unwrap_or(format!("{home}/.cache"))).join("pspi-launcher").join(name)
}

pub fn load(name: &str) -> Vec<Track> {
    let text = std::fs::read_to_string(file(name)).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let number = |i: usize| f[i].parse().unwrap_or(0);
            (f.len() == FIELDS).then(|| Track {
                path: f[0].into(),
                size: f[1].parse().unwrap_or(0),
                changed: f[2].parse().unwrap_or(0),
                added: f[3].parse().unwrap_or(0),
                title: f[4].into(),
                artist: f[5].into(),
                owner: f[6].into(),
                album: f[7].into(),
                year: f[8].into(),
                disc: number(9),
                number: number(10),
                length: number(11),
            })
        })
        .collect()
}

pub fn save(name: &str, tracks: &[Track]) -> std::io::Result<()> {
    let text: String = tracks
        .iter()
        .map(|t| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", t.path, t.size, t.changed, t.added, t.title, t.artist, t.owner, t.album, t.year, t.disc, t.number, t.length))
        .collect();
    write(name, &text)
}

pub fn write(name: &str, text: &str) -> std::io::Result<()> {
    let file = file(name);
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
    std::fs::write(file.with_extension("new"), text)?;
    std::fs::rename(file.with_extension("new"), file)
}

fn tags(t: &mut Track) -> Option<()> {
    let options = ParseOptions::new().read_cover_art(false);
    let file = Probe::open(&t.path).ok()?.options(options).guess_file_type().ok()?.read().ok()?;
    t.length = file.properties().duration().as_secs() as u32;
    let tag = file.primary_tag().or(file.first_tag())?;
    let get = |k: ItemKey| tag.get_string(k).map(|s| s.replace(|c: char| c.is_control(), " ").trim().to_string()).filter(|s| !s.is_empty());
    let count = |k: ItemKey| get(k).and_then(|s| s.split('/').next().and_then(|n| n.parse().ok())).unwrap_or(0);
    t.title = get(ItemKey::TrackTitle).unwrap_or(t.title.clone());
    t.artist = get(ItemKey::TrackArtist).unwrap_or(t.artist.clone());
    t.album = get(ItemKey::AlbumTitle).unwrap_or(t.album.clone());
    t.owner = get(ItemKey::AlbumArtist).unwrap_or_default();
    t.year = get(ItemKey::RecordingDate).or(get(ItemKey::Year)).unwrap_or_default().chars().take(4).collect();
    t.disc = count(ItemKey::DiscNumber);
    t.number = count(ItemKey::TrackNumber);
    Some(())
}

pub struct Scan {
    stop: Arc<AtomicBool>,
    pub found: Receiver<Library>,
    thread: std::thread::JoinHandle<()>,
}

impl Scan {
    pub fn new(root: String, first: bool) -> Scan {
        let (tx, found) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let asked = stop.clone();
        let thread = std::thread::spawn(move || walk(root, first, &asked, tx));
        Scan { stop, found, thread }
    }

    pub fn done(&self) -> bool {
        self.thread.is_finished()
    }

    pub fn cancel(self) -> std::thread::JoinHandle<()> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread
    }
}

fn walk(root: String, first: bool, stop: &AtomicBool, tx: Sender<Library>) {
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 19) };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let old = load("music.tsv");
    if first {
        let _ = tx.send(Library::new(old.clone()));
    }
    let mut known: HashMap<&str, &Track> = old.iter().map(|t| (t.path.as_str(), t)).collect();
    let mut tracks = vec![];
    let mut fresh = vec![];
    let mut folders = vec![PathBuf::from(root)];
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path().to_string_lossy().into_owned();
            let hidden = name.starts_with('.') || path.contains(|c: char| c.is_control());
            if hidden {
                continue;
            }
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(entry.path());
                continue;
            }
            let Some((stem, ext)) = name.rsplit_once('.') else { continue };
            if !EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let (size, changed) = (meta.size(), meta.mtime());
            let before = known.remove(path.as_str());
            if let Some(t) = before.filter(|t| t.size == size && t.changed == changed) {
                tracks.push(t.clone());
                continue;
            }
            let album = dir.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
            fresh.push(tracks.len());
            tracks.push(Track { path, size, changed, added: before.map_or(now, |t| t.added), title: stem.into(), artist: "Unknown artist".into(), album, ..Default::default() });
        }
    }
    let same = fresh.is_empty() && known.is_empty();
    if same {
        return;
    }
    let _ = tx.send(Library::new(tracks.clone()));
    while let Some(&i) = fresh.last().filter(|_| !stop.load(Ordering::Relaxed)) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tags(&mut tracks[i])));
        fresh.pop();
    }
    for &i in fresh.iter().rev() {
        tracks.remove(i);
    }
    if let Err(e) = save("music.tsv", &tracks) {
        eprintln!("cannot save the music index: {e}");
    }
    let _ = tx.send(Library::new(tracks));
}
