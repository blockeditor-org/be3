use be_sdk_beui::account::Account;
use be_sdk_beui::be_sdk_ui::bytes_label;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{AccountStorage, BlockQuery, Editor, LiveExt};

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
    let usage = Account::of(editor.host()).storage_usage().signal();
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
    let query = create_memo(move || match level.get() {
        None => BlockQuery::Roots,
        Some(block) => BlockQuery::Children(block),
    });
    let blocks = create_memo(move || editor.blocks().blocks(query.get()).get());
    let sizes = KeyedItems::new(move |(query, block)| {
        create_memo(move || editor.blocks().block_size(query, block).get())
    });
    let own = create_memo(move || {
        let block = level.get()?;
        let size = editor.blocks().block_size(BlockQuery::Block(block), block);
        Some((block, size.get().ok()??.own))
    });
    let items = create_memo(move || {
        let mut seen = blocks.get().unwrap_or_default();
        seen.retain(|info| info.access.can_view() && !info.deleted);
        let query = query.get();
        let sizes = sizes.map(seen.iter().map(|info| (query, info.id)).collect());
        let mut items: Vec<TreemapItem<Uuid>> = seen
            .iter()
            .zip(sizes.items())
            .filter_map(|(info, size)| {
                let size = size.get().ok()??;
                Some(TreemapItem {
                    key: info.id,
                    label: info.file_name().unwrap_or_else(|| "Untitled".to_owned()),
                    size: size.tree,
                    opens: size.tree > size.own,
                })
            })
            .collect();
        items.extend(own.get().and_then(|(block, size)| {
            let name = editor.blocks().info(block).get()?.file_name();
            let name = name.unwrap_or_else(|| "This block".to_owned());
            Some(TreemapItem {
                key: block,
                label: format!("{name} itself"),
                size,
                opens: false,
            })
        }));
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
