use be_sdk_beui::Loaded;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::{ContentFileCreation, Creation, Editor, FileFilter, StoredFile};
use be_type_image::BlobFile as _;
use be_type_image::{ImageContent, ImageFile};

mod picture;
mod ui;

use ui::{ImageEditor, ImagePreview};

pub struct ImageRoot;

#[component]
impl be_sdk_beui::BeuiRoot for ImageRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Loaded>
                    <ImageEditor editor={editor} />
                </Loaded>
            </Root>
        }
    }

    #[component]
    fn Preview(editor: Editor) -> NodeId {
        view! {
            <Loaded>
                <ImagePreview editor={editor} />
            </Loaded>
        }
    }

    #[component]
    fn Creation(creation: Creation) -> NodeId {
        view! {
            <ContentFileCreation
                creation
                title="New Image"
                id_prefix="image"
                filter={filter()}
                import={imported}
            />
        }
    }
}

pub(crate) fn filter() -> FileFilter {
    FileFilter::new("Images", ImageFile::FILE_EXTENSIONS, ImageFile::MIME_TYPES)
}

/// An image of the file picked, its bytes left where the host stored them: one that does not
/// decode says so in its editor (`ImageHeader::failure`).
pub(crate) fn imported(file: StoredFile) -> Result<ImageContent, String> {
    Ok(ImageFile::from_stored(file.name, file.stored))
}
