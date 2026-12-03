use std::fmt;
use std::path::PathBuf;

use crate::keys::KeySeq;

#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    File { path: PathBuf, line: usize },
    Managed { path: PathBuf, line: usize },
    Get,
    Custom { path: PathBuf, line: usize },
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub app: String,
    pub keys: KeySeq,
    pub action: Option<String>,
    pub mode: Option<String>,
    pub nickname: Option<String>,
    pub origin: Origin,
}

impl Binding {
    pub fn label(&self) -> &str {
        self.nickname.as_deref().or(self.action.as_deref()).unwrap_or("(no action)")
    }

    /// `None` means the bind isn't tied to a mode, so it meets every mode.
    pub fn same_mode(&self, other: &Binding) -> bool {
        match (&self.mode, &other.mode) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }
}

fn short(path: &PathBuf) -> String {
    path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Origin::File { path, line } => write!(f, "{}:{line}", short(path)),
            Origin::Managed { path, line } => write!(f, "{}:{line} (kb)", short(path)),
            Origin::Get => f.write_str("get"),
            Origin::Custom { path, line } => write!(f, "{}:{line} (unapplied)", short(path)),
        }
    }
}
