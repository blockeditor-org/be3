//! What a command line opens a program with.

use std::path::{Path, PathBuf};

use be_lib_ui_types::files::{DroppedFile, FileSource};
use be_lib_window_system::opened::OpenedWith;

/// What `argument` opens: a file or folder that is there, or a link, an address of any scheme. None
/// for anything else, such as an option.
pub fn named(argument: &str) -> Option<OpenedWith> {
    let path = Path::new(argument);
    if !argument.starts_with('-')
        && path.exists()
        && let Ok(path) = std::path::absolute(path)
    {
        return Some(OpenedWith::File(file(path)));
    }
    let (scheme, _) = argument.split_once(':')?;
    // One letter is a Windows drive.
    let link = scheme.len() > 1
        && scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && (scheme.chars())
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.'));
    link.then(|| OpenedWith::Link(argument.to_owned()))
}

pub(crate) fn file(path: PathBuf) -> DroppedFile {
    let name = path.file_name().unwrap_or(path.as_os_str());
    DroppedFile {
        name: name.to_string_lossy().into_owned(),
        source: FileSource::Path(path),
    }
}

#[cfg(test)]
mod tests;
