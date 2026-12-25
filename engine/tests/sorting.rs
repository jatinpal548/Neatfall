//! Whole-engine tests. Each uses its own throwaway "Downloads" folder.

use neatfall_engine::{Config, Engine};
use std::{collections::BTreeMap, fs, path::Path, time::Duration};
use tempfile::TempDir;

struct Fake {
    root: TempDir,
    engine: Engine,
}

impl Fake {
    fn new(settle_seconds: u64) -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Downloads")).unwrap();
        let engine = Self::open(root.path(), settle_seconds);
        Self { root, engine }
    }
    fn open(root: &Path, settle_seconds: u64) -> Engine {
        let config = Config {
            settle_seconds,
            ..Config::default()
        };
        Engine::new(&root.join("Downloads"), &root.join("data"), config).unwrap()
    }
    fn path(&self, name: &str) -> std::path::PathBuf {
        self.root.path().join("Downloads").join(name)
    }
    fn add(&self, name: &str, text: &str) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn tick(&mut self, secs: u64) -> usize {
        self.engine
            .tick(Duration::from_secs(secs))
            .unwrap()
            .moved
            .len()
    }
    /// Every file and its content, by relative path.
    fn files(&self) -> BTreeMap<String, String> {
        fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) {
            for e in fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, base, out);
                } else {
                    let name = p
                        .strip_prefix(base)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/");
                    out.insert(name, fs::read_to_string(&p).unwrap());
                }
            }
        }
        let base = self.path("");
        let mut out = BTreeMap::new();
        walk(&base, &base, &mut out);
        out
    }
    fn names(&self) -> Vec<String> {
        self.files().into_keys().collect()
    }
}

#[test]
fn sorts_by_type_and_leaves_folders_alone() {
    let f = Fake::new(0);
    for name in [
        "a.exe",
        "b.PNG",
        "c.pdf",
        "d.zip",
        "e.weird",
        "हिंदी फ़ाइल.mp3",
    ] {
        f.add(name, name);
    }
    f.add("College/notes.pdf", "mine");
    f.add("Projects.zip/inner.exe", "a folder with a file-like name");
    let report = f.engine.sort_now().unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(
        f.names(),
        [
            "Archives/d.zip",
            "Audio/हिंदी फ़ाइल.mp3",
            "College/notes.pdf",
            "Documents/c.pdf",
            "Images/b.PNG",
            "Installers/a.exe",
            "Other/e.weird",
            "Projects.zip/inner.exe",
        ]
    );
}

#[test]
fn preview_changes_nothing() {
    let f = Fake::new(0);
    f.add("a.pdf", "x");
    let plan = f.engine.preview().unwrap();
    assert_eq!((plan.len(), plan[0].folder.as_str()), (1, "Documents"));
    assert_eq!(f.names(), ["a.pdf"]);
    assert!(!f.path("Documents").exists());
}

#[test]
fn unfinished_downloads_stay_until_the_browser_renames_them() {
    let mut f = Fake::new(60);
    let waiting = [
        "a.zip.crdownload",
        "b.pdf.part",
        "c.tmp",
        "d.mp4.!qB",
        "e.opdownload",
    ];
    for name in waiting {
        f.add(name, "half");
    }
    f.add("reserved.pdf", "");
    assert_eq!(f.tick(0) + f.tick(1000), 0);
    fs::rename(f.path("a.zip.crdownload"), f.path("a.zip")).unwrap();
    assert_eq!(f.tick(1010), 0, "the wait starts at the rename");
    assert_eq!(f.tick(1069), 0);
    assert_eq!(f.tick(1070), 1);
    assert_eq!(f.names().len(), 6);
    assert!(f.path("Archives/a.zip").exists() && f.path("reserved.pdf").exists());
}

#[test]
fn sort_now_skips_a_file_that_just_arrived() {
    let f = Fake::new(60);
    f.add("fresh.pdf", "x");
    assert!(f.engine.sort_now().unwrap().moved.is_empty());
}

#[test]
fn a_growing_file_is_not_moved() {
    let mut f = Fake::new(60);
    f.add("big.mp4", "1");
    f.tick(0);
    f.add("big.mp4", "12");
    assert_eq!(f.tick(60), 0);
    assert_eq!(f.tick(120), 1);
}

#[test]
fn the_watcher_sleeps_only_as_long_as_needed() {
    let mut f = Fake::new(1);
    let at = Duration::from_millis;
    f.engine.tick(at(0)).unwrap();
    assert_eq!(f.engine.next_check(at(0)), at(5000), "nothing to do");
    f.add("a.pdf", "x");
    f.engine.tick(at(100)).unwrap();
    assert_eq!(
        f.engine.next_check(at(400)),
        at(20),
        "new files get close attention"
    );
    assert_eq!(f.engine.tick(at(1100)).unwrap().moved.len(), 1);
    assert_eq!(f.engine.next_check(at(1100)), at(5000), "done");
}

#[test]
fn name_clashes_keep_every_file() {
    let f = Fake::new(0);
    f.add("Documents/a.pdf", "first");
    f.add("Documents/a (1).pdf", "second");
    f.add("a.pdf", "third");
    f.engine.sort_now().unwrap();
    let files = f.files();
    assert_eq!(files["Documents/a.pdf"], "first");
    assert_eq!(files["Documents/a (1).pdf"], "second");
    assert_eq!(files["Documents/a (2).pdf"], "third");
}

#[test]
fn undo_restores_everything_exactly() {
    let f = Fake::new(0);
    f.add("Documents/a.pdf", "old");
    for name in ["a.pdf", "b.exe", "c.jpg"] {
        f.add(name, name);
    }
    let before = f.files();
    assert_eq!(f.engine.sort_now().unwrap().moved.len(), 3);
    assert_ne!(f.files(), before);
    assert_eq!(f.engine.undo(usize::MAX).unwrap().moved.len(), 3);
    assert_eq!(f.files(), before);
    assert!(
        f.engine.undo(1).unwrap().moved.is_empty(),
        "nothing left to undo"
    );
}

#[test]
fn undone_files_stay_put_even_after_a_restart_until_replaced() {
    let mut f = Fake::new(0);
    f.add("a.pdf", "x");
    assert_eq!(f.tick(0), 1);
    f.engine.undo(1).unwrap();
    assert_eq!(f.tick(500), 0);
    f.engine = Fake::open(f.root.path(), 0);
    assert_eq!(f.tick(0), 0);
    f.add("a.pdf", "a new download with the same name");
    assert_eq!(f.tick(10), 1);
}

#[test]
fn undo_never_overwrites_a_newer_file() {
    let f = Fake::new(0);
    f.add("a.pdf", "old");
    f.engine.sort_now().unwrap();
    f.add("a.pdf", "new");
    f.engine.undo(1).unwrap();
    assert_eq!(f.files()["a.pdf"], "new");
    assert_eq!(f.files()["a (1).pdf"], "old");
}

#[test]
fn choices_from_a_preview_are_respected() {
    let mut f = Fake::new(0);
    for name in ["move.pdf", "keep.pdf", "later.pdf"] {
        f.add(name, name);
    }
    let path = |name: &str| f.engine.folder().join(name);
    let outside = f.root.path().join("data/history.jsonl");
    let (sort, keep) = ([path("move.pdf"), outside], [path("keep.pdf")]);
    assert_eq!(f.engine.apply(&sort, &keep).unwrap().moved.len(), 1);
    assert_eq!(f.names(), ["Documents/move.pdf", "keep.pdf", "later.pdf"]);
    assert_eq!(f.tick(0), 1, "only later.pdf");
    assert_eq!(f.tick(500), 0, "keep.pdf stays");
}

#[test]
fn undo_one_particular_move_once() {
    let f = Fake::new(0);
    f.add("a.pdf", "a");
    f.add("b.pdf", "b");
    let id = f.engine.sort_now().unwrap().moved[0].id.clone();
    f.engine.undo_move(&id).unwrap();
    assert_eq!(f.names(), ["Documents/b.pdf", "a.pdf"]);
    assert!(f.engine.undo_move(&id).is_err());
}

#[test]
fn undo_skips_files_the_user_deleted() {
    let mut f = Fake::new(0);
    f.add("kept.pdf", "x");
    f.tick(0);
    f.add("deleted.pdf", "x");
    f.tick(1);
    fs::remove_file(f.path("Documents/deleted.pdf")).unwrap();
    let report = f.engine.undo(1).unwrap();
    assert_eq!((report.moved.len(), report.failed.len()), (1, 1));
    assert!(f.path("kept.pdf").exists());
}

#[test]
fn undo_survives_a_damaged_history_line() {
    let f = Fake::new(0);
    f.add("a.pdf", "x");
    f.engine.sort_now().unwrap();
    let log = f.root.path().join("data/history.jsonl");
    let mut text = fs::read(&log).unwrap();
    text.extend(b"{\"event\":\"move\",\"id\":\"cut off \xff");
    fs::write(&log, text).unwrap();
    f.add("b.pdf", "x");
    f.engine.sort_now().unwrap();
    assert_eq!(f.engine.undo(usize::MAX).unwrap().moved.len(), 2);
    assert_eq!(f.names(), ["a.pdf", "b.pdf"]);
}

#[test]
fn a_file_blocking_a_category_name_fails_safely() {
    let mut f = Fake::new(0);
    f.add("Images", ""); // Empty, so it is never sorted out of the way.
    f.add("a.png", "x");
    f.add("b.pdf", "x");
    let report = f.engine.tick(Duration::ZERO).unwrap();
    assert_eq!((report.moved.len(), report.failed.len()), (1, 1));
    assert_eq!(f.names(), ["Documents/b.pdf", "Images", "a.png"]);

    let soon = f.engine.tick(Duration::from_secs(10)).unwrap();
    assert!(soon.failed.is_empty(), "does not retry at every check");
    fs::remove_file(f.path("Images")).unwrap();
    assert_eq!(f.tick(600), 1, "tries again later");
}

#[test]
fn refuses_dangerous_folders() {
    let data = tempfile::tempdir().unwrap();
    let home = dirs::home_dir().unwrap();
    let drive = home.ancestors().last().unwrap();
    for folder in [home.as_path(), home.parent().unwrap(), drive] {
        assert!(
            Engine::new(folder, data.path(), Config::default()).is_err(),
            "{folder:?}"
        );
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{os::windows::fs::OpenOptionsExt, process::Command};

    #[test]
    fn open_files_wait_until_closed() {
        let f = Fake::new(0);
        f.add("a.pdf", "x");
        // Sharing everything, like many apps do, still counts as in use.
        let open = fs::OpenOptions::new()
            .read(true)
            .share_mode(7)
            .open(f.path("a.pdf"))
            .unwrap();
        assert!(f.engine.sort_now().unwrap().moved.is_empty());
        drop(open);
        assert_eq!(f.engine.sort_now().unwrap().moved.len(), 1);
    }

    #[test]
    fn a_marked_download_moves_at_once_and_an_unmarked_one_waits() {
        let mut f = Fake::new(1);
        f.add("plain.pdf", "x");
        f.add("marked.pdf", "x");
        fs::write(
            f.path("marked.pdf:Zone.Identifier"),
            "[ZoneTransfer]\r\nZoneId=3",
        )
        .unwrap();
        assert_eq!(f.tick(0), 1);
        assert_eq!(f.names(), ["Documents/marked.pdf", "plain.pdf"]);
        assert_eq!(f.tick(1), 1);

        let mut slow = Fake::new(10);
        slow.add("marked.pdf", "x");
        fs::write(
            slow.path("marked.pdf:Zone.Identifier"),
            "[ZoneTransfer]\r\nZoneId=3",
        )
        .unwrap();
        assert_eq!(slow.tick(0), 0, "a wait the user chose still applies");
    }

    #[test]
    fn hidden_files_stay() {
        let f = Fake::new(0);
        f.add("desktop.ini", "x");
        assert!(
            Command::new("attrib")
                .arg("+h")
                .arg(f.path("desktop.ini"))
                .status()
                .unwrap()
                .success()
        );
        assert!(f.engine.sort_now().unwrap().moved.is_empty());
    }

    #[test]
    fn keeps_the_downloaded_from_the_internet_mark() {
        let f = Fake::new(0);
        f.add("a.exe", "x");
        fs::write(
            f.path("a.exe:Zone.Identifier"),
            "[ZoneTransfer]\r\nZoneId=3",
        )
        .unwrap();
        f.engine.sort_now().unwrap();
        let mark = fs::read_to_string(f.path("Installers/a.exe:Zone.Identifier")).unwrap();
        assert!(mark.contains("ZoneId=3"));
    }

    #[test]
    fn very_long_names_work() {
        let f = Fake::new(0);
        let name = format!("{}.pdf", "n".repeat(230));
        let long = fs::canonicalize(f.path("")).unwrap().join(&name);
        fs::write(&long, "x").unwrap();
        let report = f.engine.sort_now().unwrap();
        assert_eq!(report.moved.len(), 1, "{:?}", report.failed);
        assert_eq!(f.engine.undo(1).unwrap().moved.len(), 1);
        assert!(long.exists());
    }
}
