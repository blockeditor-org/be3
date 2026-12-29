use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{Editor, OpenRename};
mod view;

use view::RenameView;

pub struct RenameRoot;

#[component]
impl be_sdk_beui::BeuiRoot for RenameRoot {
    #[component]
    fn Rename(editor: Editor, open: OpenRename) -> Root {
        if let Some(height) = open.sheet {
            sheet_stands_at(height as f32);
        }
        let sheet = open.sheet.is_some();
        let clear_color = match sheet {
            true => ColorRole::None,
            false => ColorRole::Surface,
        };
        view! {
            <Root clear_color>
                <RenameView editor block={open.block_id} sheet />
            </Root>
        }
    }
}
