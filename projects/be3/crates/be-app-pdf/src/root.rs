use be_sdk_beui::Loaded;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::{ContentFileCreation, Creation, Editor, FileFilter, StoredFile};
use be_type_pdf::{BlobFile, PdfContent, PdfFile};

mod pages;
mod ui;

use ui::{PdfEditor, PdfPreview};

pub struct PdfRoot;

#[component]
impl be_sdk_beui::BeuiRoot for PdfRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Loaded>
                    <PdfEditor editor={editor} />
                </Loaded>
            </Root>
        }
    }

    #[component]
    fn Preview(editor: Editor) -> NodeId {
        view! {
            <Loaded>
                <PdfPreview editor={editor} />
            </Loaded>
        }
    }

    #[component]
    fn Creation(creation: Creation) -> NodeId {
        view! {
            <ContentFileCreation
                creation
                title="New PDF"
                id_prefix="pdf"
                filter={filter()}
                import={imported}
            />
        }
    }
}

pub(crate) const DEFAULT_PAGE_SIZE: be_sdk_beui::beui::Vec2 =
    be_sdk_beui::beui::Vec2::new(612.0, 792.0);

pub(crate) fn filter() -> FileFilter {
    FileFilter::new("PDF", PdfFile::FILE_EXTENSIONS, PdfFile::MIME_TYPES)
}

/// A PDF of the file picked, its bytes left where the host stored them: one that is not a PDF
/// says so in its editor (`pdf.error`).
pub(crate) fn imported(file: StoredFile) -> Result<PdfContent, String> {
    Ok(PdfFile::from_stored(file.name, file.stored))
}
