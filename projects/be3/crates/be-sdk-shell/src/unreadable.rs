use be_sdk_beui::beui::icons::ICON_TRIANGLE_ALERT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockInfo, PickAnchor, Unreadable};

use super::menu::{BlockAction, apply, permissions};
use super::notice::NoticeBar;
use super::panel::TabInfo;
use super::workspace::Workspace;

const PART: &str = "Some of it can't be shown or changed here.";

/// Says a block cannot be read here (`BlockInfo::unreadable`): all of it, over the nothing its
/// editor shows, with an offer to delete it, which can be undone; or some of it, over the rest.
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
        <Match value={shown}>
            <Case is={Some(Unreadable::Whole)}>
                <NoticeBar
                    @test_id={"workspace.unreadable"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Unreadable block"
                    caption="Damaged, or another version's."
                >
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
            </Case>
            <Case is={Some(Unreadable::PartNewer)}>
                <NoticeBar
                    @test_id={"workspace.unreadable"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Changed in a newer version"
                    caption={PART}
                />
            </Case>
            <Case is={Some(Unreadable::PartDamaged)}>
                <NoticeBar
                    @test_id={"workspace.unreadable"}
                    glyph=ICON_TRIANGLE_ALERT
                    title="Partly damaged"
                    caption={PART}
                />
            </Case>
        </Match>
    }
}
