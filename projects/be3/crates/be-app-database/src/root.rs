use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::{Creation, Editor};
use be_sdk_database::blank_database;
use uuid::Uuid;

use crate::database_view::root::ui::{DatabaseViewEditor, DatabaseViewPreview, Shown};

/// A table, shown as its own view says.
pub struct DatabaseRoot;

#[component]
impl be_sdk_beui::BeuiRoot for DatabaseRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <DatabaseViewEditor editor={editor} shown=Shown::Table />
            </Root>
        }
    }

    #[component]
    fn Preview(editor: Editor) -> NodeId {
        view! {
            <DatabaseViewPreview editor={editor} shown=Shown::Table />
        }
    }

    async fn create_block(creation: Creation) -> Result<Uuid, String> {
        Ok(creation.create(&blank_database()))
    }
}
