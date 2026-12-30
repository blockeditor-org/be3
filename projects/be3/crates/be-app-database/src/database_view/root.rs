use be_sdk_beui::Editor;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;

pub(crate) mod calendar;
pub(crate) mod controls;
pub(crate) mod data;
pub(crate) mod display;
pub(crate) mod filters;
pub(crate) mod header;
pub(crate) mod kanban;
pub(crate) mod list;
pub(crate) mod row;
pub(crate) mod scatter;
pub(crate) mod spreadsheet;
pub(crate) mod ui;

pub use data::value_block_filter;
use ui::{DatabaseViewEditor, DatabaseViewPreview, Shown};

/// A view of a table that is a block of its own.
pub struct DatabaseViewRoot;

#[component]
impl be_sdk_beui::BeuiRoot for DatabaseViewRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <DatabaseViewEditor editor={editor} shown=Shown::View />
            </Root>
        }
    }

    #[component]
    fn Preview(editor: Editor) -> NodeId {
        view! {
            <DatabaseViewPreview editor={editor} shown=Shown::View />
        }
    }
}
