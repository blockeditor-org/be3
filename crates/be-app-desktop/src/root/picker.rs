//! Adding a window or display, where the host shows only what the person picks
//! (`PicksWindowsWatch`, Windows): the Windows bar's Add button opens a panel listing what can
//! be picked, which the host lists only while the panel is open (`PickableWindowsWatch`).

use be_sdk_beui::beui::icons::{ICON_APP_WINDOW, ICON_MONITOR, ICON_PLUS};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::{
    Editor, HostWindowId, PickableWindowsWatch, PicksWindowsWatch, WindowKind,
    desktop,
};

use super::popup::BarPopup;

const PANEL_WIDTH: Size = Size::Custom(360.0);
const SECTION_SPACING: Space = Space::Md;
const ROW_SPACING: Space = Space::Xs2;

/// Whether the host shows only what is picked, so the shell offers to add and remove.
pub(crate) fn picks(editor: Editor) -> Memo<bool> {
    editor.watch::<PicksWindowsWatch>()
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
    let pickable = editor.watch_while::<PickableWindowsWatch>(|| true);
    let of = move |kind: WindowKind| {
        create_memo(move || {
            pickable.with(|listed| {
                listed
                    .iter()
                    .filter(|listed| listed.kind == kind)
                    .map(|listed| listed.id)
                    .collect::<Vec<u64>>()
            })
        })
    };
    let displays = of(WindowKind::Display);
    let windows = of(WindowKind::Window);
    let none = create_memo(move || pickable.with(Vec::is_empty));
    let row = move |id: u64| {
        let listed = create_memo(move || {
            pickable.with(|listed| listed.iter().find(|listed| listed.id == id).cloned())
        });
        let glyph = create_memo(move || match listed.with(|listed| listed.as_ref().map(|listed| listed.kind)) {
            Some(WindowKind::Display) => ICON_MONITOR,
            _ => ICON_APP_WINDOW,
        });
        let label = create_memo(move || {
            listed.with(|listed| match listed.as_ref().map(|listed| listed.title.trim()) {
                Some(title) if !title.is_empty() => title.to_owned(),
                _ => "Untitled window".to_owned(),
            })
        });
        let close = handle.close;
        view! {
            <Button
                label
                glyph
                variant=ButtonVariant::Ghost
                @test_id={format!("desktop.pick.{id}")}
                on_click={move || {
                    editor.act(move || desktop::windows::pick(id, None).detach());
                    close.call(());
                }}
            />
        }
    };
    let section = move |heading: &'static str, listed: Memo<Vec<u64>>| {
        view! {
            <Show value={move || listed.with(|listed| !listed.is_empty())}>
                <List spacing=ROW_SPACING>
                    <Text style=TextStyle::CAPTION color=TextColor::Muted>{heading}</Text>
                    <ForEach value={listed}>|id: u64| {row(id)}</ForEach>
                </List>
            </Show>
        }
    };
    view! {
        <List spacing=SECTION_SPACING @test_id={"desktop.pick.panel"}>
            <Text style=TextStyle::HEADING>"Show a window or display"</Text>
            <Text style=TextStyle::CAPTION color=TextColor::Muted>
                "be-host shows only what you pick here, and sees no other window."
            </Text>
            {section("Displays", displays)}
            {section("Windows", windows)}
            <Show value={none}>
                <Text color=TextColor::Muted @test_id={"desktop.pick.none"}>
                    "There is nothing else to show."
                </Text>
            </Show>
        </List>
    }
}
