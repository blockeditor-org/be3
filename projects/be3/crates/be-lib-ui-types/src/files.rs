pub use crate::types::{FileFilter, FileSave, PickedFile, SavedFile, StoredFile, StoredPick};

/// A file from outside the program: dropped on its window, or picked in a file dialog
/// (`FilePick`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DroppedFile {
    pub name: String,
    pub source: FileSource,
}

/// Where a dropped file's bytes are. All but `Bytes` stay where they are, read by range, so a large
/// file is never held whole.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FileSource {
    /// At a path the program may open whenever it reads, and hand to another program: a native
    /// drop, which may be of a folder, or of more files than may be open at once.
    Path(std::path::PathBuf),
    /// Open: what the platform hands over by a descriptor alone, whose path it would refuse.
    Open(OpenFile),
    Kept(KeptFile),
    Bytes(std::sync::Arc<[u8]>),
}

/// A file read at offsets of its own choosing, from any thread, and closed once nobody holds it.
#[derive(Clone, Debug)]
pub struct OpenFile(std::sync::Arc<std::fs::File>);

impl From<std::fs::File> for OpenFile {
    fn from(file: std::fs::File) -> Self {
        Self(std::sync::Arc::new(file))
    }
}

impl std::ops::Deref for OpenFile {
    type Target = std::fs::File;

    fn deref(&self) -> &std::fs::File {
        &self.0
    }
}

/// The same open file, not one alike.
impl PartialEq for OpenFile {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for OpenFile {}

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
