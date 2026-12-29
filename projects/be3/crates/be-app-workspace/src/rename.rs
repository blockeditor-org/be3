use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{Editor, OpenRename};
mod view;

use view::RenameView;

pub struct RenameRoot;

#[component]
impl be_sdk_beui::BeuiRoot for RenameRoot {
    #[component]
    fn Rename(editor: Editor, open: OpenRename) -> NodeId {
        if let Some(height) = open.sheet {
            sheet_stands_at(height as f32);
        }
        let sheet = open.sheet.is_some();
        view! {
            <RenameView editor block={open.block_id} sheet />
        }
    }
}
