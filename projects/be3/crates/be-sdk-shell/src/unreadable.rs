use be_sdk_beui::be_block_content::{Misread, partly_unread, unread};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, PickAnchor, Unreadable};

use super::menu::{BlockAction, apply, permissions};
use super::panel::TabInfo;
use super::said::Subject;
use super::workspace::Workspace;

/// Says a block's content does not all read (`BlockInfo::unreadable`), above its editor, and
/// offers to delete one that is damaged whole or gone, which can be undone.
#[component]
pub(crate) fn UnreadableBar(workspace: Workspace, said: Subject) -> DynamicSegment<ListItem> {
    let info = said.info;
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
                <Banner
                    @test_id={"workspace.damaged"}
                    glyph=ICON_TRIANGLE_ALERT
                    title={said.titled("Damaged block")}
                    caption="It can't be read."
                >
                    <DeleteButton workspace info />
                </Banner>
            </Case>
            <Case is={Some(Unreadable::Gone)}>
                <Banner
                    @test_id={"workspace.gone"}
                    glyph=ICON_TRIANGLE_ALERT
                    title={said.titled("Lost block")}
                    caption="Part of it is gone."
                >
                    <DeleteButton workspace info />
                </Banner>
            </Case>
            <Case is={Some(Unreadable::PartNewer)}>
                <Banner
                    @test_id={"workspace.partly-unread"}
                    glyph=ICON_TRIANGLE_ALERT
                    title={said.titled(unread(Misread::Newer))}
                    caption={partly_unread(Misread::Newer)}
                />
            </Case>
            <Case is={Some(Unreadable::PartDamaged)}>
                <Banner
                    @test_id={"workspace.partly-unread"}
                    glyph=ICON_TRIANGLE_ALERT
                    title={said.titled("Partly damaged")}
                    caption={partly_unread(Misread::Damaged)}
                />
            </Case>
        </Match>
    }
}

/// Deletes the block `info` shows, where the person may.
#[component]
fn DeleteButton(workspace: Workspace, info: Memo<Option<TabInfo>>) -> NodeId {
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
