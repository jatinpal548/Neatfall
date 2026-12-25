//! Append-only history of moves, one JSON record per line.

use crate::tracker::Stamp;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::PathBuf,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Record {
    /// Written before the move, so a crash can never lose track of a file.
    Move(Move),
    /// The move above did not happen.
    Cancel { id: String },
    /// The user chose to leave this file where it is.
    Keep {
        path: PathBuf,
        len: u64,
        modified: u64,
    },
    Undo {
        id: String,
        time: u64,
        restored_to: PathBuf,
        len: u64,
        modified: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub id: String,
    /// Seconds since 1970, UTC.
    pub time: u64,
    pub from: PathBuf,
    pub to: PathBuf,
}

#[derive(Default)]
pub struct History {
    /// Moves that have not been undone, oldest first.
    pub moves: Vec<Move>,
    /// Files the user put back or chose to keep. They stay until they change.
    pub kept: HashMap<PathBuf, Stamp>,
}

pub struct Journal {
    path: PathBuf,
}

impl Journal {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn append(&self, record: &Record) -> io::Result<()> {
        self.append_all(std::slice::from_ref(record))
    }

    pub fn append_all(&self, records: &[Record]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&self.path)?;
        let mut lines = String::new();
        for record in records {
            lines.push_str(&serde_json::to_string(record)?);
            lines.push('\n');
        }
        if !ends_with_newline(&mut file)? {
            lines.insert(0, '\n'); // A crash cut the last line short.
        }
        file.write_all(lines.as_bytes())?;
        file.sync_data()
    }

    pub fn history(&self) -> io::Result<History> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(History::default()),
            Err(e) => return Err(e),
        };
        let mut history = History::default();
        let mut closed = HashSet::new();
        // Unreadable lines are skipped: one bad line must not block undo.
        for record in bytes
            .split(|b| *b == b'\n')
            .filter_map(|l| serde_json::from_slice(l).ok())
        {
            match record {
                Record::Move(m) => history.moves.push(m),
                Record::Keep {
                    path,
                    len,
                    modified,
                } => {
                    history.kept.insert(path, Stamp { len, modified });
                }
                Record::Cancel { id } => {
                    closed.insert(id);
                }
                Record::Undo {
                    id,
                    restored_to,
                    len,
                    modified,
                    ..
                } => {
                    history.kept.insert(restored_to, Stamp { len, modified });
                    closed.insert(id);
                }
            }
        }
        history.moves.retain(|m| !closed.contains(&m.id));
        Ok(history)
    }

    pub fn size(&self) -> io::Result<u64> {
        match fs::metadata(&self.path) {
            Ok(meta) => Ok(meta.len()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(e) => Err(e),
        }
    }
}

fn ends_with_newline(file: &mut File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}
