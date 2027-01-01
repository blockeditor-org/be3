//! What a row says of its block beside its name: at most two marks (`Mark`), those that matter most.
//! The rest is in Inspect.

use be_sdk_beui::be_block::{FilesSection, settings::Settings};
use be_sdk_beui::be_block_content::Root;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_CORNER_UP_RIGHT, ICON_REFRESH_CW, ICON_SETTINGS, ICON_SHARE_2, ICON_SPARKLES,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, TextAlign};
use be_sdk_beui::block_menu::ask_to_move;
use be_sdk_beui::{AccessLevel, Editor, OpenRequest};
use be_sdk_database::tags::{ShownTag, TagChip};
use uuid::Uuid;

use super::arrange::Sort;
use super::menu::{RowTools, menu_block, restore};
use super::rows::{Row, RowKey, access_hint, access_marker};
use super::ui::{row_test_id, shown_section};

const SHOWN: usize = 2;

#[derive(Clone, PartialEq)]
enum Mark {
    /// It could not be listed.
    TryAgain,
    /// Its owner offered it to this account.
    Review(Uuid),
    /// A link to a deleted block, which may be brought back.
    Restore,
    /// In Unfiled, where it has no place yet.
    Move,
    Unread(u32),
    Access(AccessLevel),
    Link,
    /// It has an access of its own, and this account sets it.
    Share(Uuid),
    Settings(Uuid),
    Tag(ShownTag),
    Tags(Vec<String>),
    Sorted(Sort),
    Generated,
}

impl Mark {
    /// Those of `row` on the page of `section`, if it is one's, the most telling first.
    fn of(editor: Editor, row: &Row, section: Option<FilesSection>) -> Vec<Self> {
        let offered = match row.key {
            RowKey::Offer(id) => Some(Self::Review(id)),
            _ => None,
        };
        let restores = row.marked_deleted && row.can_edit;
        let unfiled = section == Some(FilesSection::Unfiled) && row.can_delete;
        // What can't be opened at all says so under its name, and a section's page is no block to a person.
        let access = shown_section(editor, row).is_none().then_some(row.access);
        let access = access.filter(|_| row.id.is_some());
        let access = access.filter(|access| access.can_join() && access_marker(*access).is_some());
        // A place on Home has those on its page and in its menu.
        let shares = row.sets_access && row.access.can_manage() && !row.is_place();
        let tags = match &row.tags[..] {
            [] => None,
            [tag] => Some(Self::Tag(tag.clone())),
            tags => Some(Self::Tags(
                tags.iter().map(|tag| tag.name.clone()).collect(),
            )),
        };
        let marks = [
            row.failed.then_some(Self::TryAgain),
            offered,
            restores.then_some(Self::Restore),
            unfiled.then_some(Self::Move),
            (row.unread > 0).then_some(Self::Unread(row.unread)),
            access.map(Self::Access),
            (row.is_reference && !row.marked_deleted).then_some(Self::Link),
            row.id.filter(|_| shares).map(Self::Share),
            row.settings.filter(|_| !row.is_place()).map(Self::Settings),
            tags,
            row.sorted.map(Self::Sorted),
            row.dynamic_artifact.then_some(Self::Generated),
        ];
        marks.into_iter().flatten().take(SHOWN).collect()
    }

    fn named(&self) -> &'static str {
        match self {
            Self::TryAgain => "try-again",
            Self::Review(_) => "review",
            Self::Restore => "restore",
            Self::Move => "move",
            Self::Unread(_) => "unread",
            Self::Access(_) => "access",
            Self::Link => "link",
            Self::Share(_) => "share",
            Self::Settings(_) => "settings",
            Self::Tag(_) => "tag",
            Self::Tags(_) => "tags",
            Self::Sorted(_) => "sorted",
            Self::Generated => "generated",
        }
    }
}

/// The marks of `row`, which `item` shows.
#[component]
pub(crate) fn Marks(
    tools: RowTools,
    row: Memo<Option<Row>>,
    item: CollectionEntryHandle<RowKey>,
) -> DynamicSegment<ListItem> {
    let section = tools.tree.section();
    let marks = create_memo(move || {
        row.with(|row| {
            row.as_ref()
                .map(|row| Mark::of(tools.editor, row, section))
                .unwrap_or_default()
        })
    });
    view! {
        <ForEach value={marks} key={Mark::named}>|mark: ReadSignal<Mark>| {
            let kind = mark.with_untracked(Mark::named);
            let named = create_memo(move || format!("{}.{kind}", item.key.with(row_test_id)));
            view! {
                <List spacing=Space::None>
                    <Dynamic value={mark}>|mark: Mark|
                        <MarkFace tools row mark named row_focused={item.focused} />
                    </Dynamic>
                </List>
            }
        }</ForEach>
    }
}

#[component]
fn MarkFace(
    tools: RowTools,
    row: Memo<Option<Row>>,
    mark: Mark,
    named: Memo<String>,
    row_focused: ReadSignal<bool>,
) -> NodeId {
    let RowTools {
        editor, history, ..
    } = tools;
    let button = move |label: &'static str, glyph: Option<Glyph>, act: Box<dyn Fn()>| {
        view! {
            <MarkButton row_focused glyph label named on_click={act} />
        }
    };
    let sign = move |glyph: Glyph, label: String| {
        view! {
            <Tooltip label @test_id={named}>
                <Text color=TextColor::Muted align=TextAlign::Center>
                    <Icon glyph />
                </Text>
            </Tooltip>
        }
    };
    let blocks = move || row.get_untracked().as_ref().and_then(menu_block);
    match mark {
        Mark::TryAgain => button(
            "Try again",
            Some(ICON_REFRESH_CW),
            Box::new(move || editor.try_again()),
        ),
        Mark::Review(id) => button("Review", None, Box::new(move || editor.share(id))),
        Mark::Restore => button(
            "Restore",
            None,
            Box::new(move || restore(editor, history, row.get_untracked())),
        ),
        Mark::Move => button(
            "Move",
            None,
            Box::new(move || {
                let did = Callback::new(move |done| history.did(done));
                ask_to_move(editor, &Vec::from_iter(blocks()), did);
            }),
        ),
        Mark::Share(id) => button(
            "Share: access is set here",
            Some(ICON_SHARE_2),
            Box::new(move || editor.share(id)),
        ),
        Mark::Settings(id) => button(
            "Settings",
            Some(ICON_SETTINGS),
            Box::new(move || {
                editor.open(OpenRequest::of(id, <Settings as Root>::CONTENT_TYPE));
            }),
        ),
        Mark::Unread(count) => view! {
            <Tooltip label={format!("{count} unread")} @test_id={named}>
                <CountBadge count />
            </Tooltip>
        },
        Mark::Access(access) => match access_marker(access) {
            Some(glyph) => sign(glyph, access_hint(access).to_owned()),
            None => view! {
                <List spacing=Space::None />
            },
        },
        Mark::Link => sign(
            ICON_CORNER_UP_RIGHT,
            "A link to a block that lives elsewhere".to_owned(),
        ),
        Mark::Sorted(sort) => sign(sort.glyph(), format!("Sorted: {}", sort.label())),
        Mark::Generated => sign(ICON_SPARKLES, "Generated from another block".to_owned()),
        Mark::Tag(tag) => view! {
            <List spacing=Space::None @test_id={named}>
                <TagChip tag size=TextSize::Small />
            </List>
        },
        Mark::Tags(names) => view! {
            <Tooltip label={names.join(", ")} @test_id={named}>
                <Text size=TextSize::Small color=TextColor::Muted>
                    {format!("{} tags", names.len())}
                </Text>
            </Tooltip>
        },
    }
}

/// A button on a row, which Tab reaches while the keyboard is on that row. It is its `glyph` or
/// `leading` where it has one, else its `label`.
#[component]
pub(crate) fn MarkButton(
    row_focused: ReadSignal<bool>,
    #[prop(default = None)] glyph: Option<Glyph>,
    leading: Option<Child>,
    label: &'static str,
    named: Memo<String>,
    on_click: be_sdk_beui::beui::reactive::Callback<()>,
) -> NodeId {
    let focused = create_signal(false);
    view! {
        <Button
            @test_id={named}
            icon_only={glyph.is_some() || leading.is_some()}
            glyph
            leading
            label
            tab_stop={move || row_focused.get() || focused.get()}
            on_focus_change={focused}
            on_click
        />
    }
}
