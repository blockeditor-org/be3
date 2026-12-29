//! Adding a window or display, where the host shows only what the person picks
//! (`Desktop::picks_windows`, Windows): the Windows bar's Add button opens a panel listing what can
//! be picked, which the host lists only while the panel is open (`Desktop::on_pickable_windows`).

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::ICON_PLUS;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{Editor, HostWindowId};
use be_sdk_shell::{PickableList, picks_windows};

const PANEL_WIDTH: Size = Size::Custom(360.0);
const SECTION_SPACING: Space = Space::Md;

/// Whether the host shows only what is picked, so the shell offers to add and remove.
pub(crate) fn picks(editor: Editor) -> Memo<bool> {
    picks_windows(editor)
}

/// Stops showing a window or display the host showed because it was picked or launched.
pub(crate) fn unpick(editor: Editor, window: HostWindowId) {
    Desktop::of(editor.host()).unpick(window);
}

/// The Add button, for a host that picks (`picks`).
#[component]
pub(crate) fn PickButton(editor: Editor) -> NodeId {
    view! {
        <Button
            label="Show a window or display"
            glyph={Some(ICON_PLUS)}
            icon_only=true
            popover_width=PANEL_WIDTH
            @test_id={"desktop.pick"}
        >|handle: PopupHandle|
            <PickPanel editor handle />
        </Button>
    }
}

/// The list, built each time the panel opens: watching it is what makes the host list.
#[component]
fn PickPanel(editor: Editor, handle: PopupHandle) -> NodeId {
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
