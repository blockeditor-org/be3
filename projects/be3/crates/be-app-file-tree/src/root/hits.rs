//! What the filter finds in content (projects/be3/guides/blocks/host.md, "Search"): the search index's hits for
//! the filter's words, above the rows whose names match, each with its name and the text around the
//! match.

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::ICON_FILE_TEXT;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    BlockInfo, BlockQuery, Editor, LiveExt, OpenRequest, Search, SearchHit, SearchResults,
};
use beui::{Align, Direction, Overflow};
use uuid::Uuid;

use super::rows::RowKey;
use super::ui::PADDING;

/// The index's hits for what the filter holds, or held until the index answers for it, and whether
/// it has yet to.
pub(crate) fn content_hits(
    editor: Editor,
    filter: Memo<String>,
) -> (Memo<Vec<SearchHit>>, Memo<bool>) {
    let asked = create_memo(move || {
        let text = filter.get();
        (!text.is_empty()).then_some(Search {
            text,
            within: None,
            types: Vec::new(),
            most: 50,
        })
    });
    // What a page beneath another found stays, and is looked for again as it shows.
    let visible = editor.visible().signal();
    let results = create_memo(move || {
        let search = asked.get().filter(|_| visible.get())?;
        editor.search(search).get()
    });
    // Those of the letters before stay until the new ones come: nothing goes from under a person
    // who types on, to come back a frame later.
    let hits = create_memo(move |before: Option<&Vec<SearchHit>>| match results.get() {
        Some(results) if results.searched || !results.hits.is_empty() => results.hits,
        _ => (before.filter(|_| asked.with(Option::is_some)).cloned()).unwrap_or_default(),
    });
    let pending = create_memo(move || {
        let searched = |found: &Option<SearchResults>| found.as_ref().is_some_and(|it| it.searched);
        asked.with(Option::is_some) && !results.with(searched)
    });
    (hits, pending)
}

/// What the filter finds that Enter opens.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Answer {
    /// The first row that opens and whose name matches, which the files show in their place.
    Row(RowKey),
    Hit(HitKey),
}

/// What names a hit: its block, and where in the block it is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct HitKey {
    block: Uuid,
    key: String,
}

impl HitKey {
    pub(crate) fn of(hit: &SearchHit) -> Self {
        Self {
            block: hit.block_id,
            key: hit.key.clone(),
        }
    }
}

/// Goes to the block of the hit `key` names at its match, where its editor supports a location.
pub(crate) fn open_hit(editor: Editor, hits: Memo<Vec<SearchHit>>, key: &HitKey) {
    let hit = hits.with_untracked(|hits| hits.iter().find(|hit| HitKey::of(hit) == *key).cloned());
    let info = editor.info(key.block).current();
    let (Some(hit), Some(info)) = (hit, info) else {
        return;
    };
    let matched = hit.matched().next();
    match matched {
        Some(range) => editor.open(OpenRequest {
            at: Some(be_sdk_beui::SearchLocation {
                text: hit.snippet[range].to_owned(),
                key: hit.key,
            }),
            keyboard: true,
            ..OpenRequest::of(hit.block_id, info.block_type)
        }),
        None => editor.open(OpenRequest {
            keyboard: true,
            ..OpenRequest::of(hit.block_id, info.block_type)
        }),
    }
}

/// The rows of the hits in content, each a result of the `SearchResults` they are placed in.
#[component]
pub(crate) fn ContentHits(editor: Editor, hits: Memo<Vec<SearchHit>>) -> DynamicSegment<ListItem> {
    let keys =
        create_memo(move || hits.with(|hits| hits.iter().map(HitKey::of).collect::<Vec<_>>()));
    let shown = create_memo(move || !hits.with(Vec::is_empty));
    view! {
        <Show value={shown}>
            <Frame padding={Padding::ZERO.top(PADDING).left(PADDING).right(PADDING)}>
                <Text style={TextStyle::CAPTION.heading(3)} @test_id={"file-tree.content-hits"}>
                    "In content"
                </Text>
            </Frame>
            <Frame padding={Padding::ZERO.top(Space::Xs2).left(PADDING).right(PADDING)}>
                <SearchResultList>
                    <ForEach value={keys}>|key: HitKey|
                        <HitRow editor hits key />
                    </ForEach>
                </SearchResultList>
            </Frame>
        </Show>
    }
}

#[component]
fn HitRow(editor: Editor, hits: Memo<Vec<SearchHit>>, key: HitKey) -> NodeId {
    let block = key.block;
    let named = key.clone();
    let hit = create_memo(move || {
        hits.with(|hits| {
            let hit = hits.iter().find(|hit| HitKey::of(hit) == named);
            hit.cloned().unwrap_or_default()
        })
    });
    let info = editor.blocks(BlockQuery::Block(block)).signal();
    // Bare until it is known, which takes a frame or two.
    let label = create_memo(move || match info.get() {
        Ok(infos) => {
            (infos.first().and_then(BlockInfo::name)).unwrap_or_else(|| "Untitled".to_owned())
        }
        Err(_) => String::new(),
    });
    // The snippet around its first match, which is marked as the tree marks a name's.
    let parts = create_memo(move || {
        let hit = hit.get();
        let matched = hit.matched().next();
        match matched {
            Some(range) => (
                hit.snippet[..range.start].to_owned(),
                hit.snippet[range.clone()].to_owned(),
                hit.snippet[range.end..].to_owned(),
            ),
            None => (hit.snippet, String::new(), String::new()),
        }
    });
    let before = create_memo(move || parts.get().0);
    let matched = create_memo(move || parts.get().1);
    let after = create_memo(move || parts.get().2);
    let spoken = create_memo(move || {
        let label = label.get();
        hit.with(|hit| match hit.snippet.is_empty() {
            true => label,
            false => format!("{label}, {}", hit.snippet),
        })
    });
    view! {
        <SearchResult
            key={Answer::Hit(key)}
            label={spoken}
            @test_id={format!("file-tree.hit.{block}")}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Text color=TextColor::Muted>
                    <Icon glyph={ICON_FILE_TEXT} />
                </Text>
                <ListItem grow=1.0>
                    <List spacing=Space::None>
                        <Text overflow=Overflow::Ellipsis>{label}</Text>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>
                            {before}
                            <Mark>{matched}</Mark>
                            {after}
                        </Text>
                    </List>
                </ListItem>
            </List>
        </SearchResult>
    }
}
