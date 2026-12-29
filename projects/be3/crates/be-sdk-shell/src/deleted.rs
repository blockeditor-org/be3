use be_sdk_beui::beui::icons::{ICON_ROTATE_CCW_CLOCK, ICON_TRASH};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::notice::NoticeBar;
use super::panel::{Deleted, TabInfo};
use super::workspace::Workspace;

#[component]
pub(crate) fn DeletedBar(
    workspace: Workspace,
    info: ReadSignal<Option<TabInfo>>,
) -> DynamicSegment<ListItem> {
    let deleted = create_memo(move || {
        info.with(|info| {
            info.as_ref()
                .filter(|info| info.access.can_view())
                .and_then(|info| info.deleted.clone())
        })
    });
    let caption = create_memo(move || {
        deleted.with(
            |deleted| match deleted.as_ref().and_then(|deleted| deleted.inside.as_ref()) {
                Some(inside) => {
                    format!("This block is inside “{inside}”, which is in Recently Deleted.")
                }
                None => "This block is in Recently Deleted.".to_owned(),
            },
        )
    });
    let locked = create_memo(move || {
        deleted.with(|deleted| {
            deleted
                .as_ref()
                .is_none_or(|deleted| !workspace.can_edit(deleted.root))
        })
    });
    view! {
        <Show value={deleted}>|deleted: ReadSignal<Deleted>|
            <NoticeBar
                @test_id={"workspace.deleted"}
                glyph=ICON_TRASH
                title="Deleted block"
                caption
            >
                <Button
                    @test_id={"workspace.deleted.restore"}
                    label="Restore"
                    glyph=ICON_ROTATE_CCW_CLOCK
                    disabled={locked}
                    on_click={move || {
                        let root = deleted.with_untracked(|deleted| deleted.root);
                        let _change = workspace.editor().restore_block(root);
                    }}
                />
            </NoticeBar>
        </Show>
    }
}
