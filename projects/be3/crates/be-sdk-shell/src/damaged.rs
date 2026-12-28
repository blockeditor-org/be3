use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, PickAnchor};

use super::menu::{BlockAction, apply, permissions};
use super::notice::NoticeBar;
use super::panel::TabInfo;
use super::workspace::Workspace;

/// Says a block is damaged (`BlockInfo::damaged`), above its editor, which can't read it, and
/// offers to delete it, which can be undone.
#[component]
pub(crate) fn DamagedBar(
    workspace: Workspace,
    info: ReadSignal<Option<TabInfo>>,
) -> DynamicSegment<ListItem> {
    let shown = create_memo(move || {
        info.with(|info| {
            info.as_ref().is_some_and(|info| {
                info.damaged && info.access.can_view() && info.deleted.is_none()
            })
        })
    });
    let block = move || -> Option<(BlockInfo, Option<uuid::Uuid>)> {
        info.with(|info| {
            let info = info.as_ref()?;
            Some((workspace.info(info.item.id)?, info.container))
        })
    };
    let stays = create_memo(move || {
        block().is_none_or(|(block, container)| !permissions(&workspace, &block, container).delete)
    });
    view! {
        <Show value={shown}>
            <NoticeBar
                @test_id={"workspace.damaged"}
                glyph=ICON_TRIANGLE_ALERT
                title="Damaged block"
                caption="It can't be read."
            >
                <Button
                    @test_id={"workspace.damaged.delete"}
                    label="Delete"
                    disabled={stays}
                    on_click={move || {
                        if let Some((block, container)) = untrack(block) {
                            apply(
                                &workspace,
                                &block,
                                container,
                                BlockAction::Delete,
                                PickAnchor::Centre,
                            );
                        }
                    }}
                />
            </NoticeBar>
        </Show>
    }
}
