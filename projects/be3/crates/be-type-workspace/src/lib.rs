mod file;
mod folder;
mod workspace;

pub use file::{AnyFile, FileContent, FileHeader};
pub use folder::{Folder, FolderContent, FolderEntry};
pub use workspace::{Workspace, WorkspaceContent};

use be_block_content::plain::media_type_of;
use be_sdk_type_guest::BlobFile;

impl BlobFile for AnyFile {
    const ANY_FILE: bool = true;
    const FILE_EXTENSIONS: &'static [&'static str] = &[];
    const MIME_TYPES: &'static [&'static str] = &[];

    fn header(name: &str) -> FileHeader {
        FileHeader {
            source_name: name.to_owned(),
            media_type: media_type_of(name).to_owned(),
            ..FileHeader::default()
        }
    }

    fn media_type(header: &FileHeader, _: &[u8]) -> String {
        header.media_type.clone()
    }

    fn claims(_: &str, _: &[u8]) -> bool {
        true
    }
}

be_sdk_type_guest::be_block_types![
    be_block_content::EditorViewContent,
    FileContent { file },
    FolderContent { directory },
    WorkspaceContent { root },
];

#[cfg(test)]
mod tests;
