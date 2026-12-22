use std::cell::RefCell;

use be_sdk_beui::be_sdk_ui::bytes_label;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    AccountStorage, BlockInfo, BlockQuery, BlockSize, BlockSizes, Editor, StorageUsageWatch,
};

use uuid::Uuid;

const SPACING: Space = Space::Sm;
const MAP_HEIGHT: Size = Size::Dialog;

const NO_SERVER: &str =
    "Storage is counted by the server, and this device has not heard from it yet.";
const ABOUT_MAP: &str =
    "Each tile is a block, as large as everything it holds; go into one to see what is inside it.";

/// The account's storage against its quota, and its blocks as a treemap by the
/// bytes each tree holds.
#[component]
pub fn StoragePage(editor: Editor) -> NodeId {
    let usage = editor.watch::<StorageUsageWatch>();
    view! {
        <Page title="Storage">
            <Show
                value={move || usage.with(Option::is_some)}
                fallback={|| view! {
                    <Text style=TextStyle::CAPTION @test_id="settings.storage.unknown">
                        {NO_SERVER}
                    </Text>
                }}
            >
                <Usage usage />
            </Show>
            <Section title="What uses it" description=ABOUT_MAP>
                <Frame height=MAP_HEIGHT>
                    <BlocksBySize editor />
                </Frame>
            </Section>
        </Page>
    }
}

#[component]
fn Usage(usage: Memo<Option<AccountStorage>>) -> NodeId {
    let used = create_memo(move || {
        usage.with(|usage| usage.as_ref().map_or(0, |usage| usage.held + usage.pending))
    });
    let quota =
        create_memo(move || usage.with(|usage| usage.as_ref().and_then(|usage| usage.quota)));
    let share = create_memo(move || {
        quota
            .get()
            .filter(|quota| *quota > 0)
            .map(|quota| (used.get() as f64 / quota as f64).min(1.0) as f32)
    });
    let full = create_memo(move || share.get().is_some_and(|share| share >= 1.0));
    let summary = create_memo(move || match quota.get() {
        Some(quota) => format!("{} of {} used", bytes_label(used.get()), bytes_label(quota)),
        None => format!("{} used, with no limit", bytes_label(used.get())),
    });
    let pending =
        create_memo(move || usage.with(|usage| usage.as_ref().map_or(0, |usage| usage.pending)));
    let pending_label = create_memo(move || {
        format!(
            "{} uploaded and not yet kept in a block",
            bytes_label(pending.get())
        )
    });
    view! {
        <List spacing=SPACING>
            <Text @test_id="settings.storage.used">{summary}</Text>
            <Show value={move || quota.with(Option::is_some)}>
                <Progress
                    value={share}
                    label="Storage used"
                    fill={move || match full.get() {
                        true => ColorRole::Danger,
                        false => ColorRole::Accent,
                    }}
                />
            </Show>
            <Show value={full}>
                <Text color=TextColor::Danger>
                    "The quota is full: new uploads are refused until something is deleted."
                </Text>
            </Show>
            <Show value={move || pending.get() > 0}>
                <Text style=TextStyle::CAPTION>{pending_label}</Text>
            </Show>
        </List>
    }
}

/// The account's root blocks, then a block's children once it is gone into,
/// each sized by its tree size from the server. A block's own bytes are a tile
/// of their own beside its children, so a level adds up to the block's size.
#[component]
fn BlocksBySize(editor: Editor) -> NodeId {
    let path = create_signal(Vec::<TreemapItem<Uuid>>::new());
    let level = create_memo(move || path.with(|path| path.last().map(|item| item.key)));
    let listing = create_signal(None::<Listed>);
    let kept: Stored<RefCell<Option<Scope>>> = store(RefCell::new(None));
    let home = owner_scope().expect("the storage page is built inside a scope");
    create_binding(move || {
        let query = match level.get() {
            None => BlockQuery::Roots,
            Some(block) => BlockQuery::Children(block),
        };
        let scope = home.run(Scope::detached);
        let watched = untrack(|| {
            scope.run(|| Listed {
                blocks: editor.watch_blocks(query),
                sizes: editor.blocks().watch_sizes(query),
                own: level
                    .get()
                    .map(|block| editor.blocks().watch_sizes(BlockQuery::Block(block))),
            })
        });
        let previous = kept.value().borrow_mut().replace(scope);
        listing.set(Some(watched));
        drop(previous);
    });
    let items = create_memo(move || {
        let Some(listed) = listing.get() else {
            return Vec::new();
        };
        let mut items = tiles(&listed.blocks.get().unwrap_or_default(), |block| {
            listed.sizes.of(block)
        });
        if let Some((block, own)) = level.get().zip(listed.own) {
            let holder = editor.blocks().info(block);
            items.extend(
                holder
                    .zip(own.of(block))
                    .map(|(holder, size)| itself(&holder, size)),
            );
        }
        items
    });
    view! {
        <Treemap
            items
            path
            format={bytes_label}
            label="All blocks"
            tile_test_id="settings.storage.block"
            up_test_id="settings.storage.up"
        />
    }
}

/// What one level lists and what each takes, and at a block what it takes itself.
#[derive(Clone, PartialEq)]
struct Listed {
    blocks: Memo<Ready<Vec<BlockInfo>>>,
    sizes: BlockSizes,
    own: Option<BlockSizes>,
}

/// Each block listed as a tile of its tree size, once the host said it.
fn tiles(listed: &[BlockInfo], size: impl Fn(Uuid) -> Option<BlockSize>) -> Vec<TreemapItem<Uuid>> {
    listed
        .iter()
        .filter(|info| info.access.can_view() && !info.deleted)
        .filter_map(|info| {
            let size = size(info.id)?;
            Some(TreemapItem {
                key: info.id,
                label: info.file_name().unwrap_or_else(|| "Untitled".to_owned()),
                size: size.tree,
                opens: size.tree > size.own,
            })
        })
        .collect()
}

/// The tile of a block's own bytes, inside it beside its children.
fn itself(holder: &BlockInfo, size: BlockSize) -> TreemapItem<Uuid> {
    TreemapItem {
        key: holder.id,
        label: format!(
            "{} itself",
            holder
                .file_name()
                .unwrap_or_else(|| "This block".to_owned())
        ),
        size: size.own,
        opens: false,
    }
}
