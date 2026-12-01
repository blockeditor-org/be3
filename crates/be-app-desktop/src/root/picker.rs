//! Adding a window or display, where the host shows only what the person picks
//! (`PicksWindowsWatch`, Windows): the Windows bar's Add button opens a panel listing what can
//! be picked, which the host lists only while the panel is open (`PickableWindowsWatch`).

use be_sdk_beui::beui::icons::ICON_PLUS;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::{Editor, HostWindowId, desktop};
use be_sdk_shell::{PickableList, picks_windows};

use super::popup::BarPopup;

const PANEL_WIDTH: Size = Size::Custom(360.0);
const SECTION_SPACING: Space = Space::Md;

/// Whether the host shows only what is picked, so the shell offers to add and remove.
pub(crate) fn picks(editor: Editor) -> Memo<bool> {
    picks_windows(editor)
}

/// Stops showing a window or display the host showed because it was picked or launched.
pub(crate) fn unpick(editor: Editor, window: HostWindowId) {
    editor.act(move || desktop::windows::unpick(window).detach());
}

/// The Add button, for a host that picks (`picks`).
#[component]
pub(crate) fn PickButton(editor: Editor) -> NodeId {
    view! {
            <BarPopup
                label="Show a window or display"
                glyph={Some(ICON_PLUS)}
                icon_only=true
                width=PANEL_WIDTH
                @test_id={"desktop.pick"}
            >|handle: PopoverHandle|
                <PickPanel editor handle />
            </BarPopup>
    }
}

/// The list, built each time the panel opens: watching it is what makes the host list.
#[component]
fn PickPanel(editor: Editor, handle: PopoverHandle) -> NodeId {
    let close = handle.close;
    view! {
        <List spacing=SECTION_SPACING @test_id={"desktop.pick.panel"}>
            <Text style=TextStyle::HEADING>"Show a window or display"</Text>
            <Text style=TextStyle::CAPTION color=TextColor::Muted>
                "be-host shows only what you pick, and stops looking at other windows when this closes."
            </Text>
            <PickableList
                editor
                prefix={"desktop.pick".to_owned()}
                on_picked={Callback::new(move |()| close.call(()))}
            />
        </List>
    }
}
