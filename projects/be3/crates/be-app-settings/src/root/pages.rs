//! The pages of the settings (`OpenRequest::page`), which lie over the one they are opened from or
//! stand in a tab of their own.

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{Glyph, ICON_SQUARE_PLUS};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{Editor, OpenRequest, PagePlace};

pub(super) fn open_page(editor: Editor, place: PagePlace, open: OpenRequest) {
    editor.open(OpenRequest {
        page: Some(place),
        ..open
    });
}

/// The menu of what a click on opens a page over this one.
#[component]
pub(super) fn PageMenu(
    on_open: Callback<PagePlace>,
    #[prop(default = false)] disabled: Prop<bool>,
) -> Children<MenuItem> {
    let row = view! {
        <MenuItem
            label="Open in new tab"
            glyph=ICON_SQUARE_PLUS
            disabled
            @test_id={"settings.open-in-new-tab"}
            on_click={move || on_open.call(PagePlace::Tab)}
        />
    };
    Children::from([into_segment(row)])
}

#[component]
pub(super) fn PageButton(
    label: &'static str,
    #[prop(default = None)] glyph: Option<Glyph>,
    id: String,
    on_open: Callback<PagePlace>,
) -> NodeId {
    view! {
        <ContextMenu
            items={view! {
                <PageMenu on_open />
            }}
        >
            <Button
                icon_only={glyph.is_some()}
                glyph
                label
                @test_id={id}
                on_click={move || on_open.call(PagePlace::Over)}
            />
        </ContextMenu>
    }
}
