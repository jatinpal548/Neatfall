//! Ties settings, tracking, moving and history together.

use crate::{
    config::{Config, invalid, split_name},
    journal::{History, Journal, Move, Record},
    mover,
    tracker::{Stamp, Tracker},
};
use std::{
    collections::HashMap,
    fs::{self, File, Metadata},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Extensions browsers and download managers use for unfinished files.
const UNFINISHED: &[&str] = &[
    "crdownload",
    "part",
    "partial",
    "tmp",
    "temp",
    "download",
    "opdownload",
    "aria2",
    "!ut",
    "!qb",
    "!bt",
    "bc!",
    "fdmdownload",
    "ytdl",
];

/// While a file is this new, look again every `QUICK`, so it moves the moment
/// the browser lets go of it.
const NEW: Duration = Duration::from_secs(3);
const QUICK: Duration = Duration::from_millis(20);

/// How often to look again at a finished file that another program has open.
const RECHECK_OPEN: Duration = Duration::from_secs(1);

/// The longest the watcher sleeps when nothing is happening.
const IDLE: Duration = Duration::from_secs(5);

/// How long the watcher leaves a file alone after failing to move it.
const RETRY_AFTER: Duration = Duration::from_secs(600);

pub struct Engine {
    folder: PathBuf,
    data: PathBuf,
    config: Config,
    journal: Journal,
    tracker: Tracker,
    /// Files the watcher could not move, and when it last tried.
    failures: HashMap<PathBuf, Duration>,
    /// Files the user put back, and the history size they were read at.
    kept: (u64, HashMap<PathBuf, Stamp>),
}

struct Candidate {
    path: PathBuf,
    name: String,
    stamp: Stamp,
    meta: Metadata,
}

#[derive(Debug, PartialEq)]
pub struct Planned {
    pub path: PathBuf,
    pub name: String,
    pub folder: String,
}

/// What happened to each file. One failure never stops the others.
#[derive(Debug, Default)]
pub struct Report {
    pub moved: Vec<Move>,
    pub failed: Vec<(PathBuf, io::Error)>,
}

impl Engine {
    /// `folder` is sorted; `data` holds history and must be somewhere else.
    pub fn new(folder: &Path, data: &Path, config: Config) -> io::Result<Self> {
        config.validate()?;
        // Canonical paths also lift the 260 character limit on Windows.
        let folder = fs::canonicalize(folder)?;
        let is_home = dirs::home_dir()
            .and_then(|h| fs::canonicalize(h).ok())
            .is_some_and(|h| h.starts_with(&folder));
        if !folder.is_dir() || folder.parent().is_none() || is_home {
            return Err(invalid(format!("{} is not safe to sort", show(&folder))));
        }
        fs::create_dir_all(data)?;
        let data = fs::canonicalize(data)?;
        if data == folder {
            return Err(invalid(
                "history cannot be kept in the folder being sorted".into(),
            ));
        }
        let journal = Journal::new(data.join("history.jsonl"));
        Ok(Self {
            folder,
            data,
            config,
            journal,
            tracker: Tracker::default(),
            failures: HashMap::new(),
            kept: (0, HashMap::new()),
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn history(&self) -> io::Result<History> {
        self.journal.history()
    }

    /// Lists what `sort_now` would do. Changes nothing.
    pub fn preview(&self) -> io::Result<Vec<Planned>> {
        let now = SystemTime::now();
        Ok(
            (self.candidates(&self.journal.history()?.kept)?.into_iter())
                .filter(|c| self.is_old_enough(&c.meta, now) && !mover::in_use(&c.path))
                .map(|c| self.plan(c.path, c.name))
                .collect(),
        )
    }

    /// Sorts everything already in the folder that looks finished.
    pub fn sort_now(&self) -> io::Result<Report> {
        let _lock = self.lock()?;
        Ok(self.sort(self.preview()?))
    }

    /// Carries out the user's choices from a preview: sorts `sort` and leaves
    /// `keep` alone from now on. Paths that are not loose files here are ignored.
    pub fn apply(&self, sort: &[PathBuf], keep: &[PathBuf]) -> io::Result<Report> {
        let _lock = self.lock()?;
        let (mut plans, mut kept) = (Vec::new(), Vec::new());
        for c in self.candidates(&self.journal.history()?.kept)? {
            if keep.contains(&c.path) {
                let Stamp { len, modified } = c.stamp;
                kept.push(Record::Keep {
                    path: c.path,
                    len,
                    modified,
                });
            } else if sort.contains(&c.path) {
                plans.push(self.plan(c.path, c.name));
            }
        }
        self.journal.append_all(&kept)?;
        Ok(self.sort(plans))
    }

    pub fn set_config(&mut self, config: Config) -> io::Result<()> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    /// One pass of the background watcher. `now` is time since it started.
    pub fn tick(&mut self, now: Duration) -> io::Result<Report> {
        let _lock = self.lock()?;
        // History only ever grows, so an unchanged size means nothing new.
        let size = self.journal.size()?;
        if size != self.kept.0 {
            self.kept = (size, self.journal.history()?.kept);
        }
        let current: Vec<_> = self
            .candidates(&self.kept.1)?
            .into_iter()
            .map(|c| (c.path, c.stamp))
            .collect();
        let settle = Duration::from_secs(self.config.settle_seconds);
        let mut ready = self.tracker.settled(now, settle, current.iter().cloned());
        if self.no_wait() {
            // The mark proves the download is finished, so skip the wait.
            for (path, _) in current {
                if !ready.contains(&path) && mover::has_web_mark(&path) {
                    ready.push(path);
                }
            }
        }
        self.failures
            .retain(|_, tried| now.saturating_sub(*tried) < RETRY_AFTER);
        let plans = (ready.into_iter())
            .filter(|p| !self.failures.contains_key(p))
            .filter(|p| !mover::in_use(p))
            .filter_map(|p| {
                let name = p.file_name()?.to_str()?.to_owned();
                Some(self.plan(p, name))
            })
            .collect();
        let mut report = self.sort(plans);
        // Opened by something, such as a virus scan, just as we moved it.
        report.failed.retain(|(_, e)| !mover::is_in_use_error(e));
        for m in &report.moved {
            self.tracker.forget(&m.from);
        }
        for (path, _) in &report.failed {
            self.tracker.forget(path);
        }
        self.failures
            .extend(report.failed.iter().map(|(p, _)| (p.clone(), now)));
        Ok(report)
    }

    /// The user chose no wait. One second still guards unmarked files.
    fn no_wait(&self) -> bool {
        self.config.settle_seconds <= 1
    }

    /// How long the watcher may sleep after `tick(now)` if nothing changes.
    pub fn next_check(&self, now: Duration) -> Duration {
        let settle = Duration::from_secs(self.config.settle_seconds);
        if self.no_wait() && self.tracker.any_newer_than(now, NEW) {
            return QUICK;
        }
        match self.tracker.next(now, settle) {
            // Already settled, so it is open somewhere.
            Some(left) if left.is_zero() => RECHECK_OPEN,
            Some(left) => left.min(IDLE),
            None => IDLE,
        }
    }

    /// Puts back up to `count` moves, newest first. Moves whose file has since
    /// been deleted or moved away are reported in `failed` and not counted.
    pub fn undo(&self, count: usize) -> io::Result<Report> {
        let _lock = self.lock()?;
        let mut report = Report::default();
        for m in self.journal.history()?.moves.into_iter().rev() {
            if report.moved.len() == count {
                break;
            }
            match self.undo_one(&m) {
                Ok(restored) => {
                    report.moved.push(Move {
                        from: m.to,
                        to: restored,
                        ..m
                    });
                }
                Err(e) => report.failed.push((m.to, e)),
            }
        }
        Ok(report)
    }

    /// Puts back one particular move. Returns where the file is now.
    pub fn undo_move(&self, id: &str) -> io::Result<PathBuf> {
        let _lock = self.lock()?;
        let moves = self.journal.history()?.moves;
        let m = moves.iter().find(|m| m.id == id);
        self.undo_one(m.ok_or_else(|| invalid("this move was already undone".into()))?)
    }

    fn undo_one(&self, m: &Move) -> io::Result<PathBuf> {
        fs::symlink_metadata(&m.to)?;
        let bad = || invalid("damaged history entry".into());
        let dir = m.from.parent().ok_or_else(bad)?;
        let name = m
            .from
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(bad)?;
        let restored = move_to_free_name(&m.to, dir, name, |_| Ok(()))?;
        let stamp = stamp(&fs::symlink_metadata(&restored)?);
        self.journal.append(&Record::Undo {
            id: m.id.clone(),
            time: unix_time(),
            restored_to: restored.clone(),
            len: stamp.len,
            modified: stamp.modified,
        })?;
        Ok(restored)
    }

    fn plan(&self, path: PathBuf, name: String) -> Planned {
        let folder = self.config.folder_for(&name).to_owned();
        Planned { path, name, folder }
    }

    fn sort(&self, plans: Vec<Planned>) -> Report {
        let mut report = Report::default();
        for plan in plans {
            match self.move_one(&plan) {
                Ok(m) => report.moved.push(m),
                Err(e) => report.failed.push((plan.path, e)),
            }
        }
        report
    }

    fn move_one(&self, plan: &Planned) -> io::Result<Move> {
        let dir = self.folder.join(&plan.folder);
        fs::create_dir_all(&dir)?;
        let mut entry = None;
        let result = move_to_free_name(&plan.path, &dir, &plan.name, |to| {
            // A name taken at the last moment means another attempt.
            if let Some(Move { id, .. }) = entry.take() {
                self.journal.append(&Record::Cancel { id })?;
            }
            let m = Move {
                id: new_id(),
                time: unix_time(),
                from: plan.path.clone(),
                to: to.to_owned(),
            };
            self.journal.append(&Record::Move(m.clone()))?;
            entry = Some(m);
            Ok(())
        });
        match (result, entry) {
            (Ok(_), Some(m)) => Ok(m),
            (Err(e), Some(m)) => {
                self.journal.append(&Record::Cancel { id: m.id })?;
                Err(e)
            }
            (Err(e), None) => Err(e),
            (Ok(_), None) => unreachable!("every move is recorded first"),
        }
    }

    /// Files directly inside the folder that might be sorted.
    fn candidates(&self, kept: &HashMap<PathBuf, Stamp>) -> io::Result<Vec<Candidate>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let entry = entry?;
            // The file may vanish while we look; that is normal here.
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            // Zero bytes: browsers reserve the final name with an empty file.
            if !meta.is_file() || meta.len() == 0 || is_hidden(&name, &meta) || is_unfinished(&name)
            {
                continue;
            }
            let (path, stamp) = (entry.path(), stamp(&meta));
            if kept.get(&path) != Some(&stamp) {
                found.push(Candidate {
                    path,
                    name,
                    stamp,
                    meta,
                });
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }

    /// For one-off runs, which cannot watch the file: neither created nor
    /// modified recently. Dates in the future carry no information.
    fn is_old_enough(&self, meta: &Metadata, now: SystemTime) -> bool {
        let settle = Duration::from_secs(self.config.settle_seconds);
        [meta.created(), meta.modified()]
            .into_iter()
            .flatten()
            .filter_map(|t| now.duration_since(t).ok())
            .all(|age| age >= settle)
    }

    /// Keeps the watcher and an undo from running at the same moment.
    fn lock(&self) -> io::Result<File> {
        let file = File::create(self.data.join("engine.lock"))?;
        file.lock()?;
        Ok(file)
    }
}

/// Moves into `dir`, picking another name if one is taken meanwhile.
fn move_to_free_name(
    from: &Path,
    dir: &Path,
    name: &str,
    mut before: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let mut attempts = 0;
    loop {
        let to = mover::free_name(dir, name)?;
        before(&to)?;
        attempts += 1;
        match mover::move_new(from, &to) {
            Ok(()) => return Ok(to),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempts < 5 => {}
            Err(e) => return Err(e),
        }
    }
}

fn is_unfinished(name: &str) -> bool {
    let (_, ext) = split_name(name);
    UNFINISHED.iter().any(|u| u.eq_ignore_ascii_case(ext))
}

#[cfg(windows)]
fn is_hidden(_name: &str, meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    meta.file_attributes() & HIDDEN_OR_SYSTEM != 0
}

#[cfg(not(windows))]
fn is_hidden(name: &str, _meta: &Metadata) -> bool {
    name.starts_with('.')
}

fn stamp(meta: &Metadata) -> Stamp {
    let since_1970 = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    Stamp {
        len: meta.len(),
        modified: since_1970.map_or(0, |d| d.as_nanos() as u64),
    }
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn new_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{nanos:x}-{:x}-{:x}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// A path without the technical `\\?\` prefix.
pub fn show(path: &Path) -> String {
    let text = path.display().to_string();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").map(String::from).unwrap_or(text)
}
