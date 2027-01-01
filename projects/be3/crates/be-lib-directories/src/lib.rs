//! Where a program keeps its files, in the directories this platform gives a person's programs.

use std::path::PathBuf;

use directories_next::{BaseDirs, ProjectDirs};

/// A program's own directories. None of them need exist yet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Directories {
    /// What the person chose, such as preferences.
    pub configuration: PathBuf,
    /// What the program keeps for the person.
    pub data: PathBuf,
    /// What it writes about its runs, such as logs: with its data but on Linux.
    pub state: PathBuf,
}

impl Directories {
    /// Those of `program`, named after it, in lower case on Linux. None where the person has no
    /// home directory, as in a browser, and on Android, where a program's activity says them.
    pub fn of(program: &str) -> Option<Self> {
        if cfg!(target_os = "android") {
            return None;
        }
        let base = BaseDirs::new()?;
        let own = ProjectDirs::from("", "", program)?;
        let data = own.data_dir().to_path_buf();
        let state = match cfg!(target_os = "linux") {
            true => std::env::var_os("XDG_STATE_HOME")
                .map(PathBuf::from)
                .filter(|state| state.is_absolute())
                .unwrap_or_else(|| base.home_dir().join(".local/state"))
                .join(own.project_path()),
            false => data.clone(),
        };
        Some(Self {
            // Not `own.config_dir()`, which on Windows is a `config` within this.
            configuration: base.config_dir().join(own.project_path()),
            data,
            state,
        })
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
