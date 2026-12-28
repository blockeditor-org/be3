use be_sdk_beui::Editor;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
mod view;

use view::RenameView;

pub struct RenameRoot;

#[component]
impl be_sdk_beui::BeuiRoot for RenameRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let renaming = editor.host().renaming();
        let sheet = renaming.and_then(|rename| rename.sheet);
        if let Some(height) = sheet {
            sheet_stands_at(height as f32);
        }
        let clear_color = match sheet.is_some() {
            true => ColorRole::None,
            false => ColorRole::Surface,
        };
        let shown = match renaming {
            Some(rename) => view! {
                <RenameView editor block={rename.block_id} sheet={sheet.is_some()} />
            },
            None => view! {
                <Frame />
            },
        };
        view! {
            <Root clear_color>{shown}</Root>
        }
    }
}
