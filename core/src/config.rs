//! The `doggeboot.conf` format.
//!
//! One `key value` pair per line, `#` starts a comment. Global keys come
//! first; every `entry <id>` line starts a new entry and the keys after it
//! belong to that entry:
//!
//! ```text
//! timeout 5            # seconds, 0 = wait for a key press
//! default woofix       # entry id, or @saved for the last booted entry
//!
//! entry woofix
//!     title   Woofix OS
//!     linux   \woofix\6.12.10\vmlinuz
//!     initrd  \woofix\6.12.10\initramfs.img
//!     options root=UUID=... rw quiet
//!
//! entry windows
//!     title   Windows
//!     efi     \EFI\Microsoft\Boot\bootmgfw.efi
//! ```
//!
//! Paths are absolute on the partition DoggeBOOT was started from. Forward
//! slashes are accepted and converted to the backslashes UEFI expects.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

const DEFAULT_TIMEOUT: u32 = 5;
const MAX_TIMEOUT: u32 = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub timeout: u32,
    pub default: DefaultEntry,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultEntry {
    First,
    Saved,
    Id(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A Linux kernel started through its EFI stub.
    Linux {
        kernel: String,
        initrds: Vec<String>,
        options: String,
    },
    /// Any other EFI program, e.g. another OS's boot manager.
    Efi { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based line number.
    pub line: usize,
    pub kind: ErrorKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    UnknownKey(String),
    MissingValue,
    OutsideEntry,
    BadTimeout,
    RelativePath,
    DuplicateEntry(String),
    MissingTitle(String),
    MissingTarget(String),
    ConflictingTarget,
    LinuxOnly,
    UnknownDefault(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match &self.kind {
            ErrorKind::UnknownKey(key) => write!(f, "unknown setting \"{key}\""),
            ErrorKind::MissingValue => write!(f, "setting has no value"),
            ErrorKind::OutsideEntry => write!(f, "this setting belongs inside an entry"),
            ErrorKind::BadTimeout => write!(f, "timeout must be 0 to {MAX_TIMEOUT} seconds"),
            ErrorKind::RelativePath => write!(f, "path must start with \\"),
            ErrorKind::DuplicateEntry(id) => write!(f, "entry \"{id}\" is defined twice"),
            ErrorKind::MissingTitle(id) => write!(f, "entry \"{id}\" has no title"),
            ErrorKind::MissingTarget(id) => write!(f, "entry \"{id}\" needs linux or efi"),
            ErrorKind::ConflictingTarget => write!(f, "an entry has either linux or efi, not both"),
            ErrorKind::LinuxOnly => write!(f, "initrd and options only work with linux"),
            ErrorKind::UnknownDefault(id) => write!(f, "default entry \"{id}\" does not exist"),
        }
    }
}

impl Entry {
    /// Command line handed to the started image. The Linux EFI stub reads
    /// `initrd=` itself, relative to the partition it was loaded from.
    #[must_use]
    pub fn load_options(&self) -> String {
        match &self.target {
            Target::Efi { .. } => String::new(),
            Target::Linux {
                initrds, options, ..
            } => {
                let mut parts: Vec<String> = initrds
                    .iter()
                    .map(|path| alloc::format!("initrd={path}"))
                    .collect();
                if !options.is_empty() {
                    parts.push(options.clone());
                }
                parts.join(" ")
            }
        }
    }
}

impl Config {
    /// Index of the entry the menu starts on. `saved` is the id stored by
    /// the previous boot; it only matters with `default @saved`.
    #[must_use]
    pub fn default_index(&self, saved: Option<&str>) -> usize {
        let wanted = match &self.default {
            DefaultEntry::First => None,
            DefaultEntry::Saved => saved,
            DefaultEntry::Id(id) => Some(id.as_str()),
        };
        wanted
            .and_then(|id| self.entries.iter().position(|e| e.id == id))
            .unwrap_or(0)
    }
}

/// An entry while its lines are still being read.
struct Draft {
    line: usize,
    id: String,
    title: Option<String>,
    kernel: Option<String>,
    efi: Option<String>,
    initrds: Vec<String>,
    options: Option<String>,
}

impl Draft {
    fn finish(self) -> Result<Entry, ParseError> {
        let fail = |kind| {
            Err(ParseError {
                line: self.line,
                kind,
            })
        };
        let Some(title) = self.title else {
            return fail(ErrorKind::MissingTitle(self.id));
        };
        let target = match (self.kernel, self.efi) {
            (Some(kernel), None) => Target::Linux {
                kernel,
                initrds: self.initrds,
                options: self.options.unwrap_or_default(),
            },
            (None, Some(path)) => Target::Efi { path },
            _ => return fail(ErrorKind::MissingTarget(self.id)),
        };
        Ok(Entry {
            id: self.id,
            title,
            target,
        })
    }
}

/// Parses a whole config file.
///
/// # Errors
/// Returns the first line that breaks the format and why.
pub fn parse(text: &str) -> Result<Config, ParseError> {
    let mut timeout = DEFAULT_TIMEOUT;
    let mut default = (0, DefaultEntry::First);
    let mut entries: Vec<Entry> = Vec::new();
    let mut draft: Option<Draft> = None;

    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let fail = |kind| ParseError { line, kind };

        let content = raw.split('#').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let (key, value) = match content.split_once(char::is_whitespace) {
            Some((key, value)) => (key, value.trim()),
            None => (content, ""),
        };
        if value.is_empty() {
            return Err(fail(ErrorKind::MissingValue));
        }

        match key {
            "timeout" => {
                timeout = value
                    .parse()
                    .ok()
                    .filter(|t| *t <= MAX_TIMEOUT)
                    .ok_or(fail(ErrorKind::BadTimeout))?;
            }
            "default" => {
                let policy = match value {
                    "@saved" => DefaultEntry::Saved,
                    id => DefaultEntry::Id(id.to_string()),
                };
                default = (line, policy);
            }
            "entry" => {
                if let Some(done) = draft.take() {
                    entries.push(done.finish()?);
                }
                if entries.iter().any(|e| e.id == value) {
                    return Err(fail(ErrorKind::DuplicateEntry(value.to_string())));
                }
                draft = Some(Draft {
                    line,
                    id: value.to_string(),
                    title: None,
                    kernel: None,
                    efi: None,
                    initrds: Vec::new(),
                    options: None,
                });
            }
            "title" | "linux" | "initrd" | "options" | "efi" => {
                let d = draft.as_mut().ok_or(fail(ErrorKind::OutsideEntry))?;
                match key {
                    "title" => d.title = Some(value.to_string()),
                    "options" => d.options = Some(value.to_string()),
                    _ => {
                        let path = uefi_path(value).ok_or(fail(ErrorKind::RelativePath))?;
                        match key {
                            "linux" if d.efi.is_none() => d.kernel = Some(path),
                            "efi" if d.kernel.is_none() => d.efi = Some(path),
                            "initrd" if d.efi.is_none() => d.initrds.push(path),
                            "initrd" => return Err(fail(ErrorKind::LinuxOnly)),
                            _ => return Err(fail(ErrorKind::ConflictingTarget)),
                        }
                    }
                }
                if d.efi.is_some() && (!d.initrds.is_empty() || d.options.is_some()) {
                    return Err(fail(ErrorKind::LinuxOnly));
                }
            }
            other => return Err(fail(ErrorKind::UnknownKey(other.to_string()))),
        }
    }
    if let Some(done) = draft {
        entries.push(done.finish()?);
    }

    if let (line, DefaultEntry::Id(id)) = &default
        && !entries.iter().any(|e| &e.id == id)
    {
        return Err(ParseError {
            line: *line,
            kind: ErrorKind::UnknownDefault(id.clone()),
        });
    }

    Ok(Config {
        timeout,
        default: default.1,
        entries,
    })
}

/// Normalizes an absolute path to UEFI form; `None` if it is relative.
fn uefi_path(value: &str) -> Option<String> {
    let path = value.replace('/', "\\");
    path.starts_with('\\').then_some(path)
}
