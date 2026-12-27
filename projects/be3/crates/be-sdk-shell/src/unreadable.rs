use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, PickAnchor};

use super::dialogs::OpenDialog;
use super::menu::{BlockAction, apply, permissions};
use super::notice::NoticeBar;
use super::panel::TabInfo;
use super::workspace::Workspace;

/// Says a block cannot be read here (`BlockInfo::unreadable`), over the nothing its editor
/// shows, and offers what is left to do with it.
#[component]
pub(crate) fn UnreadableBar(
    workspace: Workspace,
    info: ReadSignal<Option<TabInfo>>,
) -> DynamicSegment<ListItem> {
    let shown = create_memo(move || {
        info.with(|info| {
            info.as_ref().is_some_and(|info| {
                info.unreadable && info.access.can_view() && info.deleted.is_none()
            })
        })
    });
    let block = move || -> Option<(BlockInfo, Option<uuid::Uuid>)> {
        info.with(|info| {
            let info = info.as_ref()?;
            Some((workspace.info(info.item.id)?, info.container))
        })
    };
    let kept =
        create_memo(move || !info.with(|info| info.as_ref().is_some_and(|info| info.can_edit)));
    let stays = create_memo(move || {
        block().is_none_or(|(block, container)| !permissions(&workspace, &block, container).delete)
    });
    view! {
        <Show value={shown}>
            <NoticeBar
                @test_id={"workspace.unreadable"}
                glyph=ICON_TRIANGLE_ALERT
                title="Unreadable block"
                caption="Another version may have saved it."
            >
                <Button
                    @test_id={"workspace.unreadable.reset"}
                    label="Reset…"
                    disabled={kept}
                    on_click={move || {
                        if let Some((block, _)) = untrack(block) {
                            workspace.open_dialog(OpenDialog::Reset(block.id));
                        }
                    }}
                />
                <Button
                    @test_id={"workspace.unreadable.delete"}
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
