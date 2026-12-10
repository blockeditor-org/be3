pub use crate::types::{FileFilter, FileSave, PickedFile, SavedFile, StoredFile, StoredPick};

/// A file from outside the program: dropped on its window, or picked in a file dialog
/// (`FilePick`). It stays where it is when the platform can read it again, which a reader reads
/// by range, so a large one is never held whole: a native file's `path`, or what the platform
/// keeps for it (`kept`: a browser's `File`); `bytes` holds it where the platform hands over
/// nothing else.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DroppedFile {
    pub name: String,
    pub path: Option<std::path::PathBuf>,
    pub bytes: Option<std::sync::Arc<[u8]>>,
    pub kept: Option<KeptFile>,
}

/// A file the platform keeps for the program, by `id`, `size` bytes, which it reads by range
/// until the program lets it go (beui-platform-web's `read_kept` and `let_go_kept`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeptFile {
    pub id: u64,
    pub size: u64,
}

/// What a file dialog answers: the file picked, none for a dialog the person cancelled, or why it
/// failed.
pub type FilePick = Result<Option<DroppedFile>, String>;

impl FileFilter {
    pub fn new(name: &str, extensions: &[&str], mime_types: &[&str]) -> Self {
        let owned = |values: &[&str]| values.iter().map(|value| (*value).to_owned()).collect();
        Self {
            name: name.to_owned(),
            extensions: owned(extensions),
            mime_types: owned(mime_types),
        }
    }
}
