//! What the app knows and does, without any window or tray code.

use neatfall_engine::{Config, Engine, config::write_whole, engine::show};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The window shows this many moves; older ones stay in the history file.
const SHOWN_MOVES: usize = 200;
/// Each box in the window's case shows this many of its newest files.
const SHOWN_FILES: usize = 12;

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    /// None means the Windows Downloads folder.
    folder: Option<PathBuf>,
    /// The user has seen the preview for this folder and agreed.
    started: bool,
    paused: bool,
}

pub struct Core {
    data: PathBuf,
    prefs: Prefs,
    engine: Option<Engine>,
    /// Why sorting cannot run at all, in words for the user.
    blocked: Option<String>,
    /// Files that could not be moved, and why.
    problems: BTreeMap<PathBuf, String>,
    clock: Instant,
    /// Held while running, so the command line watcher stays out of the way.
    _watching: Option<File>,
}

#[derive(Serialize)]
pub struct View {
    started: bool,
    paused: bool,
    folder: String,
    folder_name: String,
    blocked: Option<String>,
    problems: Vec<String>,
    moves: Vec<MoveView>,
    folders: Vec<FolderView>,
    config: Config,
}

#[derive(Serialize)]
struct MoveView {
    id: String,
    name: String,
    folder: String,
    time: u64,
    present: bool,
}

/// One of the folders files are sorted into.
#[derive(Serialize)]
struct FolderView {
    name: String,
    exists: bool,
    count: usize,
    newest: Vec<String>,
}

#[derive(Serialize)]
pub struct Choice {
    path: PathBuf,
    name: String,
    folder: String,
}

impl Core {
    pub fn open(data: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&data)?;
        let watching = File::create(data.join("watch.lock"))?;
        let watching = watching.try_lock().is_ok().then_some(watching);
        let prefs = match fs::read_to_string(data.join("app.json")) {
            // Unreadable means "not started": the user sees the preview again.
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(e) if e.kind() == ErrorKind::NotFound => Prefs::default(),
            Err(e) => return Err(e),
        };
        let mut core = Self {
            data,
            prefs,
            engine: None,
            blocked: None,
            problems: BTreeMap::new(),
            clock: Instant::now(),
            _watching: watching,
        };
        core.connect();
        Ok(core)
    }

    fn settings_path(&self) -> PathBuf {
        self.data.join("settings.json")
    }

    pub fn folder(&self) -> Option<PathBuf> {
        self.prefs.folder.clone().or_else(dirs::download_dir)
    }

    pub fn paused(&self) -> bool {
        self.prefs.paused
    }

    pub fn started(&self) -> bool {
        self.prefs.started
    }

    /// Opens the folder, or records why that is not possible.
    fn connect(&mut self) {
        self.engine = None;
        let result = if self._watching.is_none() {
            Err(
                "Neatfall is already sorting in a command line window. Close that one first."
                    .into(),
            )
        } else {
            self.try_connect()
        };
        match result {
            Ok(engine) => {
                self.engine = Some(engine);
                self.blocked = None;
            }
            Err(why) => self.blocked = Some(why),
        }
    }

    fn try_connect(&self) -> Result<Engine, String> {
        let config = Config::load(&self.settings_path())
            .map_err(|e| format!("Neatfall can’t read its settings, so nothing is being sorted. Saving new settings fixes this. ({e})"))?;
        let folder = self
            .folder()
            .ok_or("Neatfall couldn’t find your Downloads folder. Choose one in Settings.")?;
        Engine::new(&folder, &self.data, config).map_err(|e| match e.kind() {
            ErrorKind::InvalidData => {
                format!(
                    "{} is too broad to sort. Choose a different folder in Settings.",
                    show(&folder)
                )
            }
            _ => format!(
                "Neatfall can’t open {}. It will keep checking.",
                show(&folder)
            ),
        })
    }

    fn engine(&self) -> Result<&Engine, String> {
        self.engine
            .as_ref()
            .ok_or_else(|| self.blocked.clone().unwrap_or_default())
    }

    /// How long the background thread may sleep if the folder stays the same.
    pub fn next_check(&self) -> Duration {
        match &self.engine {
            Some(engine) if self.prefs.started && !self.prefs.paused => {
                engine.next_check(self.clock.elapsed())
            }
            _ => Duration::from_secs(5),
        }
    }

    /// One background pass. Returns true if the window should refresh.
    pub fn step(&mut self) -> bool {
        let before = (self.blocked.clone(), self.problems.clone());
        if self.engine.is_none() {
            self.connect();
        }
        let mut moved = false;
        if self.prefs.started
            && !self.prefs.paused
            && let Some(engine) = &mut self.engine
        {
            match engine.tick(self.clock.elapsed()) {
                Ok(report) => {
                    moved = !report.moved.is_empty();
                    self.note(report.failed);
                }
                // Reconnecting next time works out what is wrong.
                Err(_) => {
                    self.engine = None;
                    self.connect();
                }
            }
        }
        self.problems.retain(|path, _| path.exists());
        moved || before != (self.blocked.clone(), self.problems.clone())
    }

    fn note(&mut self, failed: Vec<(PathBuf, io::Error)>) {
        for (path, e) in failed {
            let text = format!(
                "{} wasn’t moved: {}. Neatfall will try again.",
                name(&path),
                reason(&e)
            );
            self.problems.insert(path, text);
        }
    }

    pub fn view(&self) -> View {
        let folder = self.folder().unwrap_or_default();
        let moves = self.engine.as_ref().and_then(|e| e.history().ok());
        let config = Config::load(&self.settings_path()).unwrap_or_default();
        View {
            started: self.prefs.started,
            paused: self.prefs.paused,
            folder: show(&folder),
            folder_name: name(&folder),
            blocked: self.blocked.clone(),
            problems: self.problems.values().cloned().collect(),
            moves: (moves.map(|h| h.moves).unwrap_or_default().into_iter().rev())
                .take(SHOWN_MOVES)
                .map(|m| MoveView {
                    name: name(&m.to),
                    folder: m.to.parent().map(name).unwrap_or_default(),
                    present: m.to.exists(),
                    id: m.id,
                    time: m.time,
                })
                .collect(),
            folders: (folder_names(&config).into_iter())
                .map(|name| look_in(&folder.join(&name), name))
                .collect(),
            config,
        }
    }

    pub fn preview(&self) -> Result<Vec<Choice>, String> {
        let plans = self.engine()?.preview().map_err(|e| sentence(&e))?;
        Ok(plans
            .into_iter()
            .map(|p| Choice {
                path: p.path,
                name: p.name,
                folder: p.folder,
            })
            .collect())
    }

    /// The user agreed to the preview.
    pub fn begin(&mut self, sort: &[PathBuf], keep: &[PathBuf]) -> Result<(), String> {
        let report = self.engine()?.apply(sort, keep).map_err(|e| sentence(&e))?;
        self.note(report.failed);
        self.change_prefs(|p| {
            p.started = true;
            p.paused = false;
        })
    }

    pub fn set_paused(&mut self, paused: bool) -> Result<(), String> {
        self.change_prefs(|p| p.paused = paused)
    }

    pub fn undo(&self, id: &str) -> Result<(), String> {
        let engine = self.engine()?;
        let moves = engine.history().map_err(|e| sentence(&e))?.moves;
        engine.undo_move(id).map(|_| ()).map_err(|e| {
            let what = moves.iter().find(|m| m.id == id).map(|m| name(&m.to));
            format!(
                "Couldn’t put {} back: {}.",
                what.unwrap_or("that file".into()),
                reason(&e)
            )
        })
    }

    pub fn undo_last(&self) -> Result<(), String> {
        self.engine()?.undo(1).map(|_| ()).map_err(|e| sentence(&e))
    }

    /// Where a sorted file is now. Only knows files Neatfall moved.
    pub fn moved_file(&self, id: &str) -> Option<PathBuf> {
        let moves = self.engine.as_ref()?.history().ok()?.moves;
        moves.into_iter().find(|m| m.id == id).map(|m| m.to)
    }

    /// A sorting folder's full path. Refuses any name not in the settings.
    pub fn sorted_folder(&self, wanted: &str) -> Option<PathBuf> {
        let config = Config::load(&self.settings_path()).ok()?;
        let name = folder_names(&config).into_iter().find(|n| n == wanted)?;
        Some(self.folder()?.join(name))
    }

    pub fn save_config(&mut self, config: Config) -> Result<(), String> {
        config
            .save(&self.settings_path())
            .map_err(|e| sentence(&e))?;
        match &mut self.engine {
            Some(engine) => engine.set_config(config).map_err(|e| sentence(&e)),
            None => {
                self.connect();
                Ok(())
            }
        }
    }

    /// A different folder needs its own preview before anything moves.
    pub fn change_folder(&mut self, folder: PathBuf) -> Result<(), String> {
        let config = Config::load(&self.settings_path()).unwrap_or_default();
        Engine::new(&folder, &self.data, config).map_err(|_| {
            format!(
                "{} can’t be sorted. Pick a folder that only holds downloads.",
                show(&folder)
            )
        })?;
        self.problems.clear();
        self.change_prefs(|p| {
            p.folder = Some(folder);
            p.started = false;
        })?;
        self.connect();
        Ok(())
    }

    fn change_prefs(&mut self, change: impl FnOnce(&mut Prefs)) -> Result<(), String> {
        let mut prefs = self.prefs.clone();
        change(&mut prefs);
        serde_json::to_string_pretty(&prefs)
            .map_err(io::Error::from)
            .and_then(|text| write_whole(&self.data.join("app.json"), &text))
            .map_err(|e| sentence(&e))?;
        self.prefs = prefs;
        Ok(())
    }
}

/// Every folder in the settings once, in the order the user sees them there.
fn folder_names(config: &Config) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let all = (config.categories.iter().map(|c| &c.folder))
        .chain(config.name_rules.iter().map(|r| &r.folder))
        .chain([&config.fallback_folder]);
    for name in all {
        // Windows treats "Images" and "images" as the same folder.
        if !names
            .iter()
            .any(|n| n.to_lowercase() == name.to_lowercase())
        {
            names.push(name.clone());
        }
    }
    names
}

fn look_in(path: &Path, name: String) -> FolderView {
    let entries = fs::read_dir(path);
    let exists = entries.is_ok();
    let mut files: Vec<_> = (entries.into_iter().flatten().flatten())
        .filter_map(|e| {
            let info = e.metadata().ok()?;
            let shown = info.is_file() && e.file_name() != "desktop.ini";
            shown.then(|| (info.modified().ok(), e.file_name()))
        })
        .collect();
    files.sort_unstable_by(|a, b| b.cmp(a));
    FolderView {
        name,
        exists,
        count: files.len(),
        newest: (files.into_iter().take(SHOWN_FILES))
            .map(|(_, file)| file.to_string_lossy().into_owned())
            .collect(),
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| show(path))
}

fn reason(e: &io::Error) -> String {
    match (e.raw_os_error(), e.kind()) {
        (Some(32 | 33), _) => "it’s open in another app".into(),
        (_, ErrorKind::NotFound) => "it’s no longer where Neatfall left it".into(),
        (_, ErrorKind::PermissionDenied) => "Windows didn’t allow it".into(),
        (_, ErrorKind::StorageFull) => "the disk is full".into(),
        (_, ErrorKind::AlreadyExists) => "a file is in the way of its folder".into(),
        _ => e.to_string(),
    }
}

fn sentence(e: &io::Error) -> String {
    let text = reason(e);
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    format!(
        "{}{}.",
        first.unwrap_or_default(),
        chars.as_str().trim_end_matches('.')
    )
}
