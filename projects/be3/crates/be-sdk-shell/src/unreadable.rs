use be_sdk_beui::be_block_content::{Misread, change_damaged, partly_unread, unread};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, PickAnchor, Unreadable};

use super::dialogs::OpenDialog;
use super::menu::{BlockAction, apply, permissions};
use super::notice::NoticeBar;
use super::panel::TabInfo;
use super::workspace::Workspace;

/// Says a block's content does not all read (`BlockInfo::unreadable`), above its editor, and
/// offers to delete one that is damaged whole or gone, which can be undone, or to discard what is
/// damaged where that is only what was changed here and not sent.
#[component]
pub(crate) fn UnreadableBar(
    workspace: Workspace,
    info: ReadSignal<Option<TabInfo>>,
) -> DynamicSegment<ListItem> {
    let shown = create_memo(move || {
        info.with(|info| {
            let info = info.as_ref()?;
            info.unreadable
                .filter(|_| info.access.can_view() && info.deleted.is_none())
        })
    });
    view! {
        <Match value={shown}>
            <Case is={Some(Unreadable::Damaged)}>
                <NoticeBar
                    @test_id={"workspace.damaged"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Damaged block"
                    caption="It can't be read."
                >
                    <DeleteButton workspace info />
                </NoticeBar>
            </Case>
            <Case is={Some(Unreadable::Unsent)}>
                <NoticeBar
                    @test_id={"workspace.damaged-unsent"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Damaged changes"
                    caption={change_damaged("this")}
                >
                    <Button
                        @test_id={"workspace.unreadable.discard"}
                        label="Discard"
                        on_click={move || {
                            let block = info.with_untracked(|info| info.as_ref().map(|info| info.item.id));
                            if let Some(block) = block {
                                workspace.open_dialog(OpenDialog::DiscardUnsent(block));
                            }
                        }}
                    />
                </NoticeBar>
            </Case>
            <Case is={Some(Unreadable::Gone)}>
                <NoticeBar
                    @test_id={"workspace.gone"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Lost block"
                    caption="Part of it is gone."
                >
                    <DeleteButton workspace info />
                </NoticeBar>
            </Case>
            <Case is={Some(Unreadable::PartNewer)}>
                <NoticeBar
                    @test_id={"workspace.partly-unread"}
                    glyph=ICON_TRIANGLE_ALERT
                    title={unread(Misread::Newer)}
                    caption={partly_unread(Misread::Newer)}
                />
            </Case>
            <Case is={Some(Unreadable::PartDamaged)}>
                <NoticeBar
                    @test_id={"workspace.partly-unread"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Partly damaged"
                    caption={partly_unread(Misread::Damaged)}
                />
            </Case>
        </Match>
    }
}

/// Deletes the block `info` shows, where the person may.
#[component]
fn DeleteButton(workspace: Workspace, info: ReadSignal<Option<TabInfo>>) -> NodeId {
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
    }
}
