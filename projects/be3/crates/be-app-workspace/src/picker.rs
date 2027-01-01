use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{Editor, OpenPicker};
mod model;
mod picking;
pub(crate) mod places;
mod rows;
mod view;

use picking::Picker;
use view::PickerView;

pub struct PickerRoot;

#[component]
impl be_sdk_beui::BeuiRoot for PickerRoot {
    #[component]
    fn Picker(editor: Editor, open: OpenPicker) -> Root {
        let picker = Picker::new(editor, open);
        view! {
            <Root clear_color=ColorRole::None>
                <PickerView picker />
            </Root>
        }
    }
}
