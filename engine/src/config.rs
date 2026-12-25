//! User settings, and the decision of which folder a file name belongs in.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// How long a file must stay unchanged before it is moved. Browsers add
    /// the "came from the internet" mark just after a download finishes, so
    /// at least one second is wise.
    pub settle_seconds: u64,
    /// Checked first, in order. Matches whole words in the file name.
    pub name_rules: Vec<NameRule>,
    /// Checked second, in order.
    pub categories: Vec<Category>,
    /// Used when nothing else matches.
    pub fallback_folder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameRule {
    pub words: Vec<String>,
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub folder: String,
    pub extensions: Vec<String>,
}

const DEFAULTS: &[(&str, &str)] = &[
    (
        "Installers",
        "exe msi msix msixbundle appx appxbundle apk xapk vsix dmg pkg deb rpm appimage iso",
    ),
    (
        "Images",
        "jpg jpeg png gif webp bmp svg heic heif avif tif tiff ico dng raw cr2 cr3 nef arw psd ai",
    ),
    (
        "Videos",
        "mp4 mov mkv avi webm wmv m4v flv mpg mpeg 3gp srt",
    ),
    ("Audio", "mp3 wav aac ogg flac m4a wma opus aiff mid midi"),
    (
        "Documents",
        "pdf doc docx xls xlsx csv ppt pptx txt rtf md odt ods odp epub",
    ),
    ("Archives", "zip rar 7z tar gz tgz bz2 xz zst"),
    (
        "Code",
        "py ipynb js ts jsx tsx html htm css json xml yaml yml java c cpp h cs go rs php rb sql sh ps1 bat",
    ),
];

impl Default for Config {
    fn default() -> Self {
        Self {
            settle_seconds: 1,
            name_rules: Vec::new(),
            categories: DEFAULTS
                .iter()
                .map(|(folder, exts)| Category {
                    folder: folder.to_string(),
                    extensions: exts.split(' ').map(String::from).collect(),
                })
                .collect(),
            fallback_folder: "Other".into(),
        }
    }
}

impl Config {
    /// A missing file means defaults. A broken file is an error: silently
    /// using defaults would move files somewhere the user did not choose.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        // Notepad and PowerShell may add a byte-order mark.
        let config: Self = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| invalid(format!("settings file {}: {e}", path.display())))?;
        config.validate()?;
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        write_whole(path, &serde_json::to_string_pretty(self)?)
    }

    pub fn validate(&self) -> io::Result<()> {
        let folders = (self.name_rules.iter().map(|r| &r.folder))
            .chain(self.categories.iter().map(|c| &c.folder))
            .chain([&self.fallback_folder]);
        for folder in folders {
            if !is_plain_folder_name(folder) {
                return Err(invalid(format!("\"{folder}\" is not a valid folder name")));
            }
        }
        Ok(())
    }

    /// The folder a file with this name should go to.
    pub fn folder_for(&self, file_name: &str) -> &str {
        let (stem, ext) = split_name(file_name);
        let words = words(stem);
        for rule in &self.name_rules {
            if rule.words.iter().any(|w| contains_phrase(&words, w)) {
                return &rule.folder;
            }
        }
        for category in &self.categories {
            if (category.extensions.iter())
                .any(|e| !ext.is_empty() && e.trim_start_matches('.').eq_ignore_ascii_case(ext))
            {
                return &category.folder;
            }
        }
        &self.fallback_folder
    }
}

/// Replaces one of our own files in a single step, so a crash cannot leave
/// half of it behind.
pub fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(&new, path)
}

pub(crate) fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// "a.tar.gz" -> ("a.tar", "gz"); ".env" -> (".env", "").
pub(crate) fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i + 1..]),
        _ => (name, ""),
    }
}

/// One folder directly inside Downloads: no paths, no "..", no names Windows
/// refuses or quietly changes.
fn is_plain_folder_name(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.ends_with(|c: char| c.is_ascii_digit()));
    !name.is_empty()
        && !reserved
        && !name.starts_with(' ')
        && !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

/// Lowercase words: "AlexResume_2025" -> ["alex", "resume", "2025"].
/// Whole words keep a "cv" rule from catching "cvs-receipt".
fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
        let boundary = prev.is_some_and(|p| {
            (p.is_lowercase() && c.is_uppercase())
                || (p.is_uppercase() && c.is_uppercase() && next_lower)
                || (p.is_numeric() != c.is_numeric())
        });
        if (boundary || is_separator(c)) && !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if !is_separator(c) {
            word.extend(c.to_lowercase());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Only ASCII punctuation and spaces separate words, so combining vowel signs
/// in scripts such as Devanagari stay inside their word.
fn is_separator(c: char) -> bool {
    c.is_whitespace() || c.is_ascii_punctuation()
}

fn contains_phrase(name: &[String], phrase: &str) -> bool {
    let phrase = words(phrase);
    !phrase.is_empty() && name.windows(phrase.len()).any(|w| w == phrase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_route_by_type() {
        let c = Config::default();
        c.validate().unwrap();
        for (name, folder) in [
            ("Setup.EXE", "Installers"),
            ("photo.jpeg", "Images"),
            ("clip.MP4", "Videos"),
            ("song.mp3", "Audio"),
            ("bill.pdf", "Documents"),
            ("src.tar.gz", "Archives"),
            ("main.py", "Code"),
            ("strange.xyz", "Other"),
            ("no_extension", "Other"),
            ("ends-with-dot.", "Other"),
            (".env", "Other"),
        ] {
            assert_eq!(c.folder_for(name), folder, "{name}");
        }
    }

    #[test]
    fn name_rules_match_whole_words_and_win_over_type() {
        let c = Config {
            name_rules: vec![NameRule {
                words: vec![
                    "resume".into(),
                    "CV".into(),
                    "offer letter".into(),
                    "रिज्यूमे".into(),
                ],
                folder: "Career".into(),
            }],
            ..Config::default()
        };
        for name in [
            "resume.pdf",
            "Alex_Resume_2025.docx",
            "AlexResume.pdf",
            "MyCV.pdf",
            "cv2.pdf",
            "Offer-Letter.pdf",
            "मेरा रिज्यूमे.pdf",
        ] {
            assert_eq!(c.folder_for(name), "Career", "{name}");
        }
        for name in ["cvs_receipt.pdf", "resumed.pdf", "letter offer.pdf"] {
            assert_eq!(c.folder_for(name), "Documents", "{name}");
        }
    }

    #[test]
    fn folders_cannot_escape_downloads() {
        for bad in [
            "", "..", ".", "a/b", r"a\b", "C:", "x.", " x", "x ", "NUL", "com1.txt",
        ] {
            let c = Config {
                fallback_folder: bad.into(),
                ..Config::default()
            };
            assert!(c.validate().is_err(), "{bad:?} was accepted");
        }
    }

    #[test]
    fn missing_file_is_defaults_but_broken_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        fs::write(&path, "\u{feff}{\"settle_seconds\": 5}").unwrap();
        assert_eq!(Config::load(&path).unwrap().settle_seconds, 5);
        for broken in [
            "{",
            "{\"settle_secnds\": 5}",
            "{\"fallback_folder\": \"..\"}",
        ] {
            fs::write(&path, broken).unwrap();
            assert!(Config::load(&path).is_err(), "{broken}");
        }
    }
}
