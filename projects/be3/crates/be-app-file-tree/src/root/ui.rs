use std::cell::{Cell, RefCell};
use std::collections::hash_map::Entry;
use std::rc::Rc;

use be_lib_stable_hash::{HashMap, HashSet};
use beui::Overflow;

use be_sdk_beui::account::Account;
use be_sdk_beui::be_block::{FilesSection, WORKSPACE_TYPE, settings::Settings};
use be_sdk_beui::be_block_content::Root;
use be_sdk_beui::be_sdk_ui::{BlockTypes, bytes_label};
use be_sdk_beui::beui::clipboard::{Blocks, ClipBlock, ClipFormat as _, ListedIn, formats};
use be_sdk_beui::beui::datetime::DateTime;
use be_sdk_beui::beui::drag::Carry;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_MOVE, ICON_REFRESH_CW, ICON_SETTINGS, ICON_SHARE_2, ICON_SPARKLES,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{ClipItem, NodeId, Rect};
use be_sdk_beui::sections::files_section;
use be_sdk_beui::{
    AccountRole, Arrival, BlockFilter, Editor, EditorExt, Lifted, LiveExt, MovedBlock, NewBlock,
    OpenRequest, PagePlace, PickPurpose, Press, block_icon_color, phone_layout, utc_offset,
};
use be_sdk_beui::{BlockParent, BlockQuery, DropAction};
use be_sdk_database::tags::{ShownTag, TagChip};
use uuid::Uuid;

use super::arrange::{Arrangements, Display, Sort};
use super::bar::{PageHead, SidebarHead, page_menu};
use super::history::History;
use super::hits::{Answer, ContentHits, HitKey, content_hits, open_hit};
use super::icons::IconGrid;
use super::menu::{RowMenu, RowTools, has_menu, open_page, open_section, paste_into, tab_of};
use super::rename::Renaming;
use super::rows::{
    Inspection, Row, RowKey, Tree as FileTree, access_hint, access_marker, nothing_in, size_label,
};
use be_sdk_beui::beui::TextAlign;
use be_sdk_beui::beui::styled::Span;
use be_sdk_beui::block_menu::Exporter;
use be_sdk_beui::moving::{CANNOT_TELL, Done, Gaining, called, moved_to, use_gaining};
use beui::{Align, Direction};

pub(crate) const PADDING: Space = Space::Md;
const ROW_SPACING: Space = Space::Sm;
const FIELD_SPACING: Space = Space::Xs2;
const SETTINGS_TYPE: Uuid = <Settings as Root>::CONTENT_TYPE;

#[component]
pub fn FileTreeEditor(editor: Editor) -> NodeId {
    let arrangements = Arrangements::new(editor);
    let tree = FileTree::watch(editor, arrangements);
    let outline = tree.outline();
    let keys = create_memo(move || {
        outline.with(|rows| rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>())
    });
    let history = History::new(editor);
    let renaming = Renaming::new(editor, tree, keys, history);
    let collection = ComponentRef::new();
    let phone = phone_layout();
    // Beside or over the tabs it has no tab of its own, whose bar would hold its menu.
    let sidebar = create_memo(move || tree.root().is_none() && !phone.get());
    let picker = picker(editor, sidebar, renaming, history, collection);
    let exporter = Exporter::new(editor);
    let inspecting = create_signal(None::<Inspection>);
    let inspected_from = NodeRef::new();
    let query = create_signal(String::new());
    let found = create_memo(move || query.with(|query| filtered(tree, keys, &filter_of(query))));
    // Of the rows that are not shown, none is acted on.
    let selected = create_signal(Vec::<RowKey>::new());
    let selection = create_memo(move || {
        let selected = selected.with(|rows| rows.iter().cloned().collect::<HashSet<_>>());
        let shown = found.with(|found| found.keys.clone()).into_iter();
        shown
            .filter(|key| selected.contains(key))
            .collect::<Vec<_>>()
    });
    let focused = tree.focused();
    let selecting = create_signal(false);
    // Opening another file ends the mode as well.
    create_effect_on(
        move || (focused.get(), selecting.get()),
        move |(focused, on), before| {
            if !on || before.is_some_and(|(before, _)| before != focused) {
                selecting.set(false);
                selected.set(Vec::from_iter(focused.clone()));
            }
        },
    );
    let tools = RowTools {
        editor,
        tree,
        picker,
        exporter,
        inspecting,
        inspected_from,
        renaming,
        history,
        collection,
        arrangements,
        selection,
    };
    let menu = page_menu(tools, query);
    if tree.root().is_some() {
        focus_first(editor, keys, collection);
    }
    let content_node = NodeRef::new();
    editor.frame(&content_node);
    view! {
        <List spacing=Space::None>
            <Show value={sidebar}>
                <SidebarHead menu />
            </Show>
            <ListItem grow=1.0>
                <FilesPage tools found query selected selecting content_node />
            </ListItem>
            <Inspector editor inspecting={inspecting} opened_from={inspected_from} />
        </List>
    }
}

/// Has the page of a container start on its first row, once it has both that and the keyboard, unless
/// the person went somewhere in it first.
fn focus_first(
    editor: Editor,
    keys: Memo<Vec<RowKey>>,
    collection: ComponentRef<CollectionApi<RowKey>>,
) {
    let keyboard = editor.has_keyboard();
    let started = store(Cell::new(false));
    create_effect(move || {
        if started.value().get() || !keyboard.get() {
            return;
        }
        let Some(first) = keys.with(|keys| keys.first().cloned()) else {
            return;
        };
        started.value().set(true);
        if focused_node().is_none()
            && let Some(collection) = collection.try_get()
        {
            collection.focus(first);
        }
    });
}

/// A page of the files: the filter, then the rows of its tree or its container's icons.
#[component]
fn FilesPage(
    tools: RowTools,
    found: Memo<Found>,
    query: Signal<String>,
    selected: Signal<Vec<RowKey>>,
    selecting: Signal<bool>,
    content_node: NodeRef,
) -> NodeId {
    let RowTools {
        editor,
        tree,
        renaming,
        collection,
        arrangements,
        selection,
        ..
    } = tools;
    // On the page above every workspace, one of the two trees.
    let display = create_memo(move || arrangements.display(editor.block_id()));
    let tiles = create_memo(move || display.get().tiles());
    let rows = create_memo(move || match display.get() {
        Display::ComfortableTree => TreeSize::Comfortable,
        _ => TreeSize::Compact,
    });
    let focused = tree.focused();

    let item = move |key: RowKey| {
        let row = tree.find(&key);
        CollectionItem {
            label: row
                .as_ref()
                .map(|row| row.label.clone())
                .unwrap_or_default(),
            description: row
                .as_ref()
                .filter(|row| row.id.is_some())
                .map(|row| row_kind(editor, row))
                .unwrap_or_default(),
            heading: row
                .as_ref()
                .is_some_and(|row| row.section || row.id.is_none()),
            expandable: row.as_ref().is_some_and(|row| row.expandable),
            expanded: row.as_ref().is_some_and(|row| row.expanded),
            ..CollectionItem::default()
        }
    };

    let open = move |CollectionOpen {
                         key,
                         clicks,
                         beside,
                     }: CollectionOpen<RowKey>| {
        let Some(row) = tree.find(&key) else {
            return;
        };
        if let RowKey::Offer(id) = key {
            editor.share(id);
            return;
        }
        let place = match beside {
            true => PagePlace::Tab,
            false => PagePlace::Over,
        };
        let goes_on = clicks != 1;
        // One click folds a section, as it does any heading, and two take that back.
        if let RowKey::Section(section) = key
            && (beside || goes_on)
        {
            if clicks == 2 && !beside {
                tree.toggle(&key, row.expanded);
            }
            open_section(editor, section, place, beside && goes_on);
            return;
        }
        if row.is_container() && !matches!(key, RowKey::RecentTab(_)) {
            open_page(editor, &row, place, beside && goes_on);
            return;
        }
        if row.section || key == RowKey::RecentMore {
            tree.toggle(&key, row.expanded);
            return;
        }
        // One click shows a block and leaves the keyboard in the files, to go through them; two, or
        // Enter, go on in it.
        if let Some(open) = tab_of(editor, &row) {
            editor.open(OpenRequest {
                keyboard: goes_on,
                ..open
            });
        }
    };

    let drag: RowDrag<RowKey> = Func::new(move |keys: Vec<RowKey>| {
        let rows = each_once(topmost(tree, &keys));
        let named = match &rows[..] {
            [] => return None,
            [row] => row.label.clone(),
            rows => format!("{} blocks", rows.len()),
        };
        let blocks = rows.iter().filter_map(|row| {
            Some(ClipBlock {
                id: row.id?,
                organization: None,
                block_type: row.block_type,
                title: row.label.clone(),
                listed_in: row.source.block().map(|container| ListedIn {
                    container,
                    linked: row.is_reference,
                }),
            })
        });
        let blocks = Blocks {
            blocks: blocks.collect(),
        };
        let opens = match &rows[..] {
            [row] => tab_of(editor, row),
            _ => None,
        };
        let carried = Carried(rows.into_iter().filter_map(CarriedRow::of).collect());
        let carry = Carry::new(carried.clone()).noted(move || {
            view! {
                <CarriedNote tools carried={carried.clone()} />
            }
        });
        let items = vec![blocks.to_item()];
        Some(match opens {
            Some(open) => {
                let (number, _) = Uuid::new_v4().as_u64_pair();
                carry.leaves_or_opens(items, named, number, move |carried| {
                    let lifted = Some(match carried {
                        true => Lifted::As(number),
                        false => Lifted::LetGo(number),
                    });
                    editor.open(OpenRequest {
                        lifted,
                        ..open.clone()
                    });
                })
            }
            None => carry.leaves_as(items, named),
        })
    });

    let filter = create_memo(move || query.with(|query| filter_of(query)));
    let filtering = create_memo(move || !filter.with(String::is_empty));
    let shown_keys = create_memo(move || found.get().keys);
    let (content, looking) = content_hits(editor, filter);
    let count = create_memo(move |before: Option<&String>| {
        if !filtering.get() {
            return String::new();
        }
        let hits = found.with(|found| found.hits);
        let in_content = content.with(Vec::len);
        match (hits, in_content) {
            // What it said of the letters before stays until it is known.
            (0, 0) if looking.get() => before.cloned().unwrap_or_default(),
            (0, 0) => format!("Nothing matches \u{201c}{}\u{201d}", query.get().trim()),
            (0, 1) => "1 match in content".to_owned(),
            (0, in_content) => format!("{in_content} matches in content"),
            (1, 0) => "1 match".to_owned(),
            (hits, 0) => format!("{hits} matches"),
            (hits, in_content) => format!("{hits} by name, {in_content} in content"),
        }
    });
    let answers = create_memo(move || {
        let named = found.with(|found| found.first.clone()).map(Answer::Row);
        content.with(|hits| {
            let hits = hits.iter().map(|hit| Answer::Hit(HitKey::of(hit)));
            named.into_iter().chain(hits).collect::<Vec<_>>()
        })
    });
    // What Enter opens is said with the count where it is a row, which the field does not name as it
    // does a hit.
    let said = create_memo(move || {
        if !filtering.get() {
            return String::new();
        }
        let named = found.with(|found| found.first.clone());
        match named.and_then(|key| tree.find(&key)) {
            Some(row) => format!("{}. Enter opens {}", count.get(), row.label),
            None => count.get(),
        }
    });
    let highlighted = create_signal(None::<RowKey>);
    let highlight = move |answer: Option<Answer>| {
        let row = answer.and_then(|answer| match answer {
            Answer::Row(key) => Some(key),
            Answer::Hit(_) => None,
        });
        if let Some(collection) = collection.try_get()
            && let Some(key) = &row
        {
            collection.reveal(key);
        }
        highlighted.set(row);
    };
    let choose = move |answer: Answer| match answer {
        Answer::Row(key) => open(CollectionOpen {
            key,
            clicks: 0,
            beside: false,
        }),
        Answer::Hit(key) => open_hit(editor, content, &key),
    };
    let label = create_memo(move || {
        let container = tree.root().and_then(|root| tree.find(&root));
        container.map_or_else(
            || "Search files".to_owned(),
            |row| format!("Search {}", row.label),
        )
    });
    // It scrolls away with the rows.
    let above = BuildFn::new(move || {
        view! {
            <List spacing=Space::None>
                <Frame padding={Padding::ZERO.bottom(PADDING)}>
                    <PageHead tools label query />
                </Frame>
                <Show value={filtering}>
                    <Frame padding={Padding::ZERO.bottom(PADDING)}>
                        <Text style=TextStyle::CAPTION @test_id={"file-tree.matches"}>{count}</Text>
                    </Frame>
                    <ContentHits editor hits={content} />
                </Show>
                {tree.section().map(|section| view! {
                    <Show value={tree.empty()}>
                        <EmptySection section />
                    </Show>
                })}
            </List>
        }
    });
    view! {
        <SearchResults
            query
            results={answers}
            label
            said
            on_highlight={highlight}
            on_select={choose}
        >||
            <Frame
                @node_ref={&content_node}
                @test_id={match tree.root() {
                    Some(_) => "file-tree.page".to_owned(),
                    None => "file-tree.files".to_owned(),
                }}
                fill_insets=true
                border={move || {
                    let into = tree.root().map(RowDrop::Into);
                    let takes = into.is_some() && collection.get().over() == into;
                    takes.then_some(Border::new(ColorRole::Accent).width(Stroke::Focus))
                }}
            >
                <PointerOver over={tree.under_pointer()}>
                    <Collection
                        api=collection
                        item={item}
                        current={focused}
                        highlighted
                        menu={move |key: RowKey| {
                            has_menu(tree, &key).then(|| {
                                ItemMenu::new(move || view! {
                                    <RowMenu tools key={key.clone()} />
                                })
                            })
                        }}
                        editing={renaming.editing()}
                        drag={drag}
                        drops={row_drops(tools)}
                        pastes={move |key: RowKey| {
                            match tree.find(&key).is_some_and(|row| row.can_add) {
                                true => vec![formats::BLOCKS.to_owned()],
                                false => Vec::new(),
                            }
                        }}
                        on_paste={move |(key, pasted): (RowKey, ClipItem)| {
                            paste_into(tools, tree.find(&key), pasted)
                        }}
                        on_open={open}
                        selected={selection}
                        on_select={selected}
                        selecting
                        on_edit={move |key: RowKey| renaming.start(key)}
                        on_rename={move |(key, name): (RowKey, String)| renaming.rename(&key, &name)}
                        on_cancel_edit={move |key: RowKey| renaming.finish(&key)}
                    >||
                        <Dynamic value={tiles}>|tiles: Option<TileSize>| {
                            match tiles {
                                None => view! {
                                    <RowTree
                                        tools
                                        size={rows}
                                        shown={shown_keys}
                                        filter
                                        above={move || above.call()}
                                    />
                                },
                                Some(size) => view! {
                                    <IconGrid
                                        tools
                                        size
                                        shown={shown_keys}
                                        above={move || above.call()}
                                    />
                                },
                            }
                        }</Dynamic>
                    </Collection>
                </PointerOver>
            </Frame>
        </SearchResults>
    }
}

/// What the page of a section that lists nothing says in the place of its rows.
#[component]
fn EmptySection(section: FilesSection) -> NodeId {
    let message = match section {
        FilesSection::Unfiled => "What is made without a place chosen for it is listed here.",
        FilesSection::Shared => "What others share with you is listed here.",
        FilesSection::Deleted => "What you delete is listed here, and can be restored.",
    };
    view! {
        <EmptyState title={nothing_in(section)} message @test_id={"file-tree.empty"} />
    }
}

#[component]
fn RowTree(
    tools: RowTools,
    size: Memo<TreeSize>,
    shown: Memo<Vec<RowKey>>,
    filter: Memo<String>,
    above: BuildFn<NodeId>,
) -> NodeId {
    let RowTools { editor, tree, .. } = tools;
    view! {
        <CollectionTree
            keys={shown}
            depth={move |key: RowKey| tree.find(&key).map_or(0, |row| row.depth)}
            ancestors={move |key: RowKey| ancestors(&key)}
            size
            padding=PADDING
            entry_test_id={move |key: RowKey| row_test_id(&key)}
            reveal_test_id={"file-tree.reveal".to_owned()}
            on_expand={move |(key, expanded): (RowKey, bool)| tree.toggle(&key, !expanded)}
            on_reveal={move |key: RowKey| {
                if let RowKey::Block(path) = &key {
                    tree.open_to(path);
                }
            }}
            above={move || above.call()}
            leading={move |item: CollectionEntryHandle<RowKey>| view! {
                <RowGlyph row={tree.row(move || item.key.get())} />
            }}
        >|item: CollectionEntryHandle<RowKey>| {
            let row = tree.row(move || item.key.get());
            let workspace = create_memo(move || row.with(|row| row.as_ref().is_some_and(|row| row.is_workspace())));
            view! {
                <Frame>
                    <Dynamic value={workspace}>|workspace: bool| {
                        match workspace {
                            true => view! {
                                <SectionRow editor={editor} row={row} item filter={filter} />
                            },
                            false => view! {
                                <TreeRow editor={editor} row={row} item filter={filter} />
                            },
                        }
                    }</Dynamic>
                </Frame>
            }
        }</CollectionTree>
    }
}

#[component]
fn Inspector(
    editor: Editor,
    inspecting: Signal<Option<Inspection>>,
    opened_from: NodeRef,
) -> NodeId {
    let field = |read: fn(&Inspection) -> &String| {
        create_memo(move || {
            inspecting.with(|shown| shown.as_ref().map(read).cloned().unwrap_or_default())
        })
    };
    let name = field(|shown| &shown.name);
    let block = create_memo(move || inspecting.with(|shown| shown.as_ref().map(|it| it.block)));
    let id = create_memo(move || block.get().map(|id| id.to_string()).unwrap_or_default());
    let block_type = field(|shown| &shown.block_type);
    let author = field(|shown| &shown.author);
    let parent = field(|shown| &shown.parent);
    let references = field(|shown| &shown.references);
    let access = field(|shown| &shown.access);
    let generated = field(|shown| &shown.generated);
    let shown_as = field(|shown| &shown.shown_as);
    // Asked for only while the dialog shows it, as every edit in the block changes it.
    let size = create_memo(move || {
        let block = block.get()?;
        let size = editor.block_size(BlockQuery::Block(block), block);
        Some(size.get())
    });
    let size = create_memo(move || match size.get() {
        None | Some(Err(_)) => "Loading…".to_owned(),
        Some(Ok(None)) => "Unknown".to_owned(),
        Some(Ok(Some(size))) => size_label(size),
    });
    let came = Account::of(editor).came_from().signal();
    let came = create_memo(move || {
        let block = block.get()?;
        came.with(|came| {
            let came = came.iter().find(|came| came.block == block)?;
            let at = came.at.div_euclid(1000) + i64::from(utc_offset());
            let date = DateTime::from_unix(at).date;
            let (day, month, year) = (date.day, date.month_name(), date.year);
            Some(format!("“{}”, {day} {month} {year}", came.account))
        })
    });
    let dismiss = move || inspecting.set(None);
    view! {
        <Dialog
            open={move || inspecting.with(Option::is_some)}
            title="Inspect"
            anchor={DialogAnchor::Control(opened_from)}
            id="file-tree.inspect"
            on_dismiss={dismiss}
        >
            <List spacing=ROW_SPACING>
                <Field label="Name" value={name} named="name" />
                <Field label="ID" value={id} named="id" />
                <Field label="Type" value={block_type} named="type" />
                <Field label="Author" value={author} named="author" />
                <Field label="Parent" value={parent} named="parent" />
                <Show value={came}>|came: ReadSignal<String>|
                    <Field
                        label="Came from"
                        value={create_memo(move || came.get())}
                        named="came-from"
                    />
                </Show>
                <Field label="References" value={references} named="references" />
                <Field label="Your access" value={access} named="access" />
                <Field label="Generated" value={generated} named="generated" />
                <Field label="Shown here as" value={shown_as} named="shown-as" />
                <Field label="Size" value={size} named="size" />
            </List>
        </Dialog>
    }
}

#[component]
fn Field(label: Prop<String>, value: Memo<String>, named: String) -> NodeId {
    view! {
        <List spacing=FIELD_SPACING>
            <Text style=TextStyle::CAPTION>{label}</Text>
            <Text color=TextColor::Default @test_id={format!("file-tree.inspect.{named}")}>
                {value}
            </Text>
        </List>
    }
}

pub(crate) fn new_workspace(editor: Editor, renaming: Renaming, history: History) {
    let id = editor.create_block(
        NewBlock::written(WORKSPACE_TYPE, None, BlockParent::Root).named("New workspace"),
    );
    // It is there, and taken back as what is put there is.
    let made = editor.place_block(id, WORKSPACE_TYPE, BlockParent::Root, false);
    history.changed(vec![made]);
    renaming.rename_when_shown(id, None);
}

fn ancestors(key: &RowKey) -> Vec<RowKey> {
    match key {
        RowKey::Block(path) => (1..path.len())
            .map(|length| RowKey::Block(path[..length].to_vec()))
            .collect(),
        RowKey::Recent
        | RowKey::RecentTab(_)
        | RowKey::RecentMore
        | RowKey::Offered
        | RowKey::Offer(_)
        | RowKey::Section(_)
        | RowKey::System
        | RowKey::Note(_)
        | RowKey::SectionNote(_)
        | RowKey::SystemNote
        | RowKey::Pinned(_) => Vec::new(),
    }
}

fn section_named(section: FilesSection) -> &'static str {
    match section {
        FilesSection::Unfiled => "unfiled",
        FilesSection::Shared => "shared",
        FilesSection::Deleted => "deleted",
    }
}

pub(crate) fn row_test_id(key: &RowKey) -> String {
    let named = match key {
        RowKey::Block(path) => path
            .last()
            .map_or_else(|| "block".to_owned(), Uuid::to_string),
        RowKey::Recent => "recent".to_owned(),
        RowKey::RecentTab(view) => format!("recent.{view}"),
        RowKey::RecentMore => "recent.more".to_owned(),
        RowKey::Offered => "offered".to_owned(),
        RowKey::Offer(id) => format!("offer.{id}"),
        RowKey::Section(section) => section_named(*section).to_owned(),
        RowKey::System => "system".to_owned(),
        RowKey::Note(path) => format!("note.{}", path.len()),
        RowKey::SectionNote(section) => format!("note.{}", section_named(*section)),
        RowKey::SystemNote => "note.system".to_owned(),
        RowKey::Pinned(path) => match path.get(1) {
            Some(id) => format!("pinned.{id}"),
            None => "pinned".to_owned(),
        },
    };
    format!("file-tree.{named}")
}

#[component]
fn TreeRow(
    editor: Editor,
    row: Memo<Option<Row>>,
    item: CollectionEntryHandle<RowKey>,
    filter: Memo<String>,
) -> NodeId {
    let row_focused = item.focused;
    let label = create_memo(move || row.get().map(|row| row.label).unwrap_or_default());
    let (before, hit, after) = highlighted(label, filter);
    let tag_keys = create_memo(move || {
        row.get()
            .map(|row| row.tags.iter().map(|tag| tag.id).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    let access = create_memo(move || {
        row.get()
            .filter(|row| row.id.is_some() && shown_section(editor, row).is_none())
            .and_then(|row| access_marker(row.access))
    });
    let access_label = create_memo(move || {
        row.get()
            .map(|row| access_hint(row.access))
            .unwrap_or_default()
            .to_owned()
    });
    let glyph_size = glyph_size();
    let (detail, detailed, inline) = detail(editor, row);
    let beside = create_memo(move || match inline.get() {
        true => format!("  {}", detail.get()),
        false => String::new(),
    });
    let unread = create_memo(move || row.with(|row| row.as_ref().map_or(0, |row| row.unread)));
    let generated_color = TextColor::Muted;
    let access_color = TextColor::Muted;
    let muted = move || {
        row.with(|row| {
            row.as_ref()
                .is_none_or(|row| row.automatic || row.id.is_none() || row.marked_deleted)
        })
    };
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <ListItem grow=1.0>
                <List spacing=Space::None>
                    <Text
                        color={move || match muted() {
                            true => TextColor::Muted,
                            false => TextColor::Default,
                        }}
                        weight={move || match row.with(|row| row.as_ref().is_some_and(|row| row.section || row.unread > 0)) {
                            true => Weight::Semibold,
                            false => Weight::Regular,
                        }}
                        overflow=Overflow::Ellipsis
                    >
                        {before}
                        <Mark>{hit}</Mark>
                        {after}
                        <Span size=TextSize::Detail color=TextColor::Muted>{beside}</Span>
                    </Text>
                    <Show value={detailed}>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{detail}</Text>
                    </Show>
                </List>
            </ListItem>
            <ForEach value={tag_keys}>|tag: Uuid| {
                let shown = create_memo(move || {
                    row.get()
                        .and_then(|row| row.tags.into_iter().find(|held| held.id == tag))
                        .unwrap_or(ShownTag { id: tag, name: String::new(), color: Default::default() })
                });
                view! {
                    <TagChip tag={shown} size=TextSize::Small />
                }
            }</ForEach>
            <Show
                value={move || row.with(|row| row.as_ref().is_some_and(|row| row.dynamic_artifact))}
            >
                <Tooltip label="Generated from another block">
                    <Text size={glyph_size} color={generated_color} align=TextAlign::Center>
                        <Icon glyph=ICON_SPARKLES />
                    </Text>
                </Tooltip>
            </Show>
            <SortMark row />
            <Show value={move || row.with(|row| row.as_ref().is_some_and(|row| row.failed))}>
                <RowButton
                    row_focused={row_focused}
                    glyph=ICON_REFRESH_CW
                    label="Try again"
                    named={move || format!("{}.try-again", item.key.with(row_test_id))}
                    on_click={move || editor.try_again()}
                />
            </Show>
            <Show value={move || unread.get() > 0}>
                <Tooltip
                    label={move || format!("{} unread", unread.get())}
                    @test_id={move || format!("{}.unread", item.key.with(row_test_id))}
                >
                    <CountBadge count={unread} />
                </Tooltip>
            </Show>
            <Show value={move || access.with(Option::is_some)}>
                <Tooltip label={access_label}>
                    <Text size={glyph_size} color={access_color} align=TextAlign::Center>
                        <Icon glyph={access} />
                    </Text>
                </Tooltip>
            </Show>
            <Show value={move || row.with(|row| row.as_ref().is_some_and(has_actions))}>
                <RowActions editor={editor} row={row} key={item.key} row_focused={row_focused} />
            </Show>
        </List>
    }
}

#[component]
fn RowGlyph(row: Memo<Option<Row>>) -> Children<ListItem> {
    let glyph = create_memo(move || row.get().and_then(|row| row.glyph));
    let glyph_size = glyph_size();
    let theme = use_theme();
    Children::from([into_segment(view! {
        <Show value={move || glyph.with(Option::is_some)}>
            <Text
                size={glyph_size}
                color={move || {
                    let color = row.with(|row| row.as_ref().and_then(|row| row.icon_color));
                    block_icon_color(&theme, color)
                }}
                align=TextAlign::Center
            >
                <Icon glyph={glyph} />
            </Text>
        </Show>
    })])
}

#[component]
fn SectionRow(
    editor: Editor,
    row: Memo<Option<Row>>,
    item: CollectionEntryHandle<RowKey>,
    filter: Memo<String>,
) -> NodeId {
    let row_focused = item.focused;
    let label = create_memo(move || row.get().map(|row| row.label).unwrap_or_default());
    let (before, hit, after) = highlighted(label, filter);
    let (detail, detailed, _) = detail(editor, row);
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <ListItem grow=1.0>
                <List spacing=Space::None>
                    <Text weight=Weight::Semibold overflow=Overflow::Ellipsis>
                        {before}
                        <Mark>{hit}</Mark>
                        {after}
                    </Text>
                    <Show value={detailed}>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{detail}</Text>
                    </Show>
                </List>
            </ListItem>
            <SortMark row />
            <Show value={move || row.with(|row| row.as_ref().is_some_and(has_actions))}>
                <RowActions editor={editor} row={row} key={item.key} row_focused={row_focused} />
            </Show>
        </List>
    }
}

/// On a container listed sorted, the order it is sorted in: its rows are not in its own order.
#[component]
fn SortMark(row: Memo<Option<Row>>) -> Children<ListItem> {
    let sorted = create_memo(move || row.get().and_then(|row| row.sorted));
    let glyph_size = glyph_size();
    Children::from([into_segment(view! {
        <Show value={sorted}>|sorted: ReadSignal<Sort>|
            <Tooltip label={move || format!("Sorted: {}", sorted.get().label())}>
                <Text size={glyph_size} color=TextColor::Muted align=TextAlign::Center>
                    <Icon glyph={move || sorted.get().glyph()} />
                </Text>
            </Tooltip>
        </Show>
    })])
}

/// The line under a row's name, and whether it shows there (comfortable) or, for a
/// row with a detail of its own such as Unfiled's, after the name on one line (compact).
fn detail(editor: Editor, row: Memo<Option<Row>>) -> (Memo<String>, Memo<bool>, Memo<bool>) {
    let size = use_tree_size();
    let detail = create_memo(move || {
        let Some(row) = row.get().filter(|row| row.id.is_some()) else {
            return String::new();
        };
        if let Some(detail) = row.detail {
            return detail;
        }
        let kind = row_kind(editor, &row);
        match row.size {
            None | Some(0) => kind,
            Some(bytes) => format!("{kind} · {}", bytes_label(bytes)),
        }
    });
    let own =
        create_memo(move || row.with(|row| row.as_ref().is_some_and(|row| row.detail.is_some())));
    let detailed =
        create_memo(move || size.get() == TreeSize::Comfortable && !detail.with(String::is_empty));
    let inline = create_memo(move || {
        own.get() && size.get() == TreeSize::Compact && !detail.with(String::is_empty)
    });
    (detail, detailed, inline)
}

/// The section of the files whose page `row`, one of Recent, shows: not a block to a person, so its
/// kind and its access are not said.
pub(crate) fn shown_section(editor: Editor, row: &Row) -> Option<FilesSection> {
    files_section(editor, row.id?)
}

/// What a row's block is, as its detail says: how much a container holds, else its kind.
fn row_kind(editor: Editor, row: &Row) -> String {
    if shown_section(editor, row).is_some() {
        return String::new();
    }
    if row.is_container() || row.expandable {
        return match row.references {
            1 => "1 item".to_owned(),
            count => format!("{count} items"),
        };
    }
    editor
        .block_types()
        .get()
        .display_name(row.block_type)
        .unwrap_or("Block")
        .to_owned()
}

fn glyph_size() -> Memo<TextSize> {
    let size = use_tree_size();
    create_memo(move || match size.get() {
        TreeSize::Compact => TextSize::Small,
        TreeSize::Comfortable => TextSize::Name,
    })
}

#[component]
pub(crate) fn OpenWith(editor: Editor, row: Memo<Option<Row>>) -> MenuItem {
    let block = create_memo(move || {
        row.get()
            .filter(|row| row.access.can_view())
            .and_then(|row| Some((row.id?, row.block_type)))
    });
    let file_name = create_memo(move || row.get().and_then(|row| row.file_name));
    let editors = create_memo(move || {
        let types = editor.block_types().get();
        block.get().map_or_else(Vec::new, |(_, block_type)| {
            types
                .editors_for(block_type, file_name.get().as_deref())
                .into_iter()
                .map(|entry| (entry.editor, entry.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    let keys = create_memo(move || {
        editors.with(|editors| editors.iter().map(|(id, _)| *id).collect::<Vec<_>>())
    });
    view! {
        <MenuItem
            label="Open with"
            glyph=ICON_MOVE
            disabled={move || keys.with(Vec::is_empty)}
            @test_id={"file-tree.open-with".to_owned()}
        >
            <ForEach value={keys}>|chosen: Uuid|
                <MenuItem
                    label={move || {
                        editors.with(|editors| {
                            editors
                                .iter()
                                .find(|(id, _)| *id == chosen)
                                .map(|(_, name)| name.clone())
                                .unwrap_or_default()
                        })
                    }}
                    @test_id={format!("file-tree.open-with.{chosen}")}
                    on_click={move || {
                        if let Some((id, block_type)) = block.get_untracked() {
                            editor.open(OpenRequest {editor: Some(chosen), ..OpenRequest::of(id, block_type)});
                        }
                    }}
                />
            </ForEach>
        </MenuItem>
    }
}

#[component]
fn RowButton(
    row_focused: ReadSignal<bool>,
    glyph: Glyph,
    label: &'static str,
    named: Prop<String>,
    on_click: be_sdk_beui::beui::reactive::Callback<()>,
) -> NodeId {
    let focused = create_signal(false);
    view! {
        <Button
            @test_id={named}
            icon_only=true
            glyph={glyph}
            label={label}
            tab_stop={move || row_focused.get() || focused.get()}
            on_focus_change={focused}
            on_click={on_click}
        />
    }
}

fn has_actions(row: &Row) -> bool {
    (row.sets_access && row.access.can_manage()) || row.settings.is_some()
}

#[component]
fn RowActions(
    editor: Editor,
    row: Memo<Option<Row>>,
    key: Memo<RowKey>,
    row_focused: ReadSignal<bool>,
) -> NodeId {
    let named = move |part: &'static str| move || format!("{}.{part}", key.with(row_test_id));
    let settings = create_memo(move || row.get().and_then(|row| row.settings));
    let share = move || {
        if let Some(id) = row.get_untracked().and_then(|row| row.id) {
            editor.share(id);
        }
    };
    let open_settings = move || {
        if let Some(settings) = settings.get_untracked() {
            editor.open(OpenRequest::of(settings, SETTINGS_TYPE));
        }
    };
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
            <Show
                value={move || {
                    row.with(|row| {
                        row.as_ref()
                            .is_some_and(|row| row.sets_access && row.access.can_manage())
                    })
                }}
            >
                <RowButton
                    row_focused={row_focused}
                    glyph=ICON_SHARE_2
                    label="Share: access is set here"
                    named={named("share")}
                    on_click={share}
                />
            </Show>
            <Show value={move || settings.with(Option::is_some)}>
                <RowButton
                    row_focused={row_focused}
                    glyph=ICON_SETTINGS
                    label="Settings"
                    named={named("settings")}
                    on_click={open_settings}
                />
            </Show>
        </List>
    }
}

/// The rows carried, in their order.
#[derive(Clone)]
pub(crate) struct Carried(Vec<CarriedRow>);

#[derive(Clone)]
struct CarriedRow {
    id: Uuid,
    block_type: Uuid,
    label: String,
    source: BlockParent,
    is_reference: bool,
    key: RowKey,
    can_reorder: bool,
}

impl CarriedRow {
    fn of(row: Row) -> Option<Self> {
        Some(Self {
            id: row.id?,
            block_type: row.block_type,
            label: row.label,
            source: row.source,
            is_reference: row.is_reference,
            key: row.key,
            can_reorder: row.can_reorder,
        })
    }

    /// A block no row here lists, and that is in no other here.
    fn outside(id: Uuid, block_type: Uuid, label: String) -> Self {
        Self {
            id,
            block_type,
            label,
            source: BlockParent::Detached,
            is_reference: false,
            key: RowKey::Block(vec![id]),
            can_reorder: true,
        }
    }

    /// Whether it is one of the children listed in `parent`.
    fn is_child_of(&self, parent: &RowKey) -> bool {
        container_key(&self.key).as_ref() == Some(parent)
    }
}

/// The rows of `keys` that show a block, but for those beneath another of them, which go where it
/// goes.
pub(crate) fn topmost(tree: FileTree, keys: &[RowKey]) -> Vec<Row> {
    let among: HashSet<&RowKey> = keys.iter().collect();
    keys.iter()
        .filter(|key| !ancestors(key).iter().any(|above| among.contains(above)))
        .filter_map(|key| tree.find(key))
        .filter(|row| row.id.is_some())
        .collect()
}

/// `rows` with each block once: a block listed in several places moves out of the one it lives in,
/// where that is among them, rather than one that links to it.
pub(crate) fn each_once(rows: Vec<Row>) -> Vec<Row> {
    let mut once: Vec<Row> = Vec::new();
    let mut places = HashMap::default();
    for row in rows {
        match places.entry(row.id) {
            Entry::Vacant(place) => {
                place.insert(once.len());
                once.push(row);
            }
            Entry::Occupied(place) if !row.is_reference => once[*place.get()] = row,
            Entry::Occupied(_) => {}
        }
    }
    once
}

/// What the files take, into folders and among a folder's children: their own rows, and blocks
/// carried in from elsewhere.
fn row_drops(tools: RowTools) -> Vec<RowDrops<RowKey>> {
    let RowTools { editor, tree, .. } = tools;
    let above = containers_above(editor, tree);
    vec![
        RowDrops::placed(
            move |carried: Carried| {
                RowPlaces::pointed(move || {
                    places(tools, above, carried.clone(), || DropAction::Move)
                })
            },
            move |carried: Carried, drop| {
                let Some(landing) = Landing::of(tree, drop) else {
                    return;
                };
                land(tools, carried, landing, DropAction::Move, |row, folder| {
                    editor.move_block(row.id, row.block_type, row.source, folder, row.is_reference)
                });
            },
        ),
        RowDrops::placed(
            move |arrival: Arrival| {
                RowPlaces::pointed(move || {
                    let blocks = arrival.blocks().unwrap_or_default();
                    let arrival = arrival.clone();
                    places(tools, above, arrived(tools, &blocks), move || {
                        arrival.action()
                    })
                })
            },
            move |arrival: Arrival, drop| {
                let blocks = arrival.blocks().unwrap_or_default();
                if let Some(landing) = Landing::of(tree, drop) {
                    land_arrivals(tools, &blocks, arrival.action(), landing);
                }
            },
        ),
    ]
}

/// The containers the one whose page this is lies in.
fn containers_above(editor: Editor, tree: FileTree) -> Memo<HashSet<Uuid>> {
    let page = match tree.root() {
        Some(RowKey::Block(path)) => path.last().copied(),
        _ => None,
    };
    let above = store(page.map(|id| editor.blocks(BlockQuery::Parents(id))));
    create_memo(move || {
        let known = above.with(|above| above.as_ref().and_then(|above| above.get().ok()));
        let known = known.into_iter().flatten();
        known.map(|block| block.id).collect()
    })
}

/// Blocks carried in from elsewhere as rows: those listed here where they are carried from, or else
/// where they live, and others.
fn arrived(tools: RowTools, blocks: &[ClipBlock]) -> Carried {
    let RowTools { editor, tree, .. } = tools;
    let row = |block: &ClipBlock| {
        let source = match block.listed_in {
            Some(listed) => Some(BlockParent::Block(listed.container)),
            None => editor.info(block.id).get().and_then(|info| info.parent),
        };
        let source = source.unwrap_or(BlockParent::Detached);
        let listed = tree.outline().with_untracked(|outline| {
            let mut rows = outline.iter().filter(|row| row.id == Some(block.id));
            let row = rows.find(|row| {
                let container = container_key(&row.key).and_then(|key| tree.find(&key));
                let within = container.and_then(|container| container.id);
                within.map(BlockParent::Block) == Some(source)
            });
            row.map(|row| row.key.clone())
        });
        CarriedRow {
            source,
            is_reference: block.listed_in.is_some_and(|listed| listed.linked),
            key: listed.unwrap_or_else(|| RowKey::Block(vec![block.id])),
            ..CarriedRow::outside(block.id, block.block_type, block.title.clone())
        }
    };
    Carried(blocks.iter().map(row).collect())
}

/// Drops blocks carried in from elsewhere where `landing` says, as the drag asks: moved there, linked
/// from it, or copied into it.
fn land_arrivals(tools: RowTools, blocks: &[ClipBlock], action: DropAction, landing: Landing) {
    let editor = tools.editor;
    let place = move |row: &CarriedRow, folder: Uuid, linked: bool| {
        editor.place_block(row.id, row.block_type, BlockParent::Block(folder), linked)
    };
    match action {
        DropAction::Move => {
            let listed = |id: Uuid| blocks.iter().find(|block| block.id == id)?.listed_in;
            land(
                tools,
                arrived(tools, blocks),
                landing,
                action,
                |row, folder| {
                    match listed(row.id) {
                        Some(_) => editor.move_block(
                            row.id,
                            row.block_type,
                            row.source,
                            folder,
                            row.is_reference,
                        ),
                        // Out of wherever it is, which the host knows.
                        None => place(row, folder, false),
                    }
                },
            );
        }
        DropAction::Reference => {
            let linked = |row: &CarriedRow, folder| place(row, folder, true);
            land(tools, arrived(tools, blocks), landing, action, linked);
        }
        DropAction::Copy => {
            // One act, once the last copy is made.
            let copies = Rc::new(RefCell::new((blocks.len(), vec![None; blocks.len()])));
            for (at, block) in blocks.iter().enumerate() {
                let (copies, landing) = (Rc::clone(&copies), landing.clone());
                let title = block.title.clone();
                let asked = editor.copy_blocks(block.id, BlockParent::Block(landing.folder));
                let _ = editor.then(asked, move |copied| {
                    let mut copies = copies.borrow_mut();
                    match copied {
                        Ok(copy) => {
                            copies.1[at] = copy.map(|(copy, copy_type)| {
                                CarriedRow::outside(copy, copy_type, title)
                            });
                        }
                        Err(failure) => {
                            editor.report_failure(format!(
                                "The block could not be copied here. {failure}"
                            ));
                        }
                    }
                    copies.0 -= 1;
                    if copies.0 == 0 {
                        let made = std::mem::take(&mut copies.1).into_iter().flatten();
                        let made = Carried(made.collect());
                        land(tools, made, landing, action, |row, folder| {
                            place(row, folder, false)
                        });
                    }
                });
            }
        }
    }
}

fn holds(key: &RowKey, id: Uuid) -> bool {
    match key {
        RowKey::Block(path) => path.contains(&id),
        RowKey::Pinned(path) => path.last() == Some(&id),
        RowKey::Offer(offered) => *offered == id,
        RowKey::Recent
        | RowKey::RecentTab(_)
        | RowKey::RecentMore
        | RowKey::Offered
        | RowKey::Section(_)
        | RowKey::System
        | RowKey::Note(_)
        | RowKey::SectionNote(_)
        | RowKey::SystemNote => false,
    }
}

fn container_key(key: &RowKey) -> Option<RowKey> {
    match key {
        RowKey::Block(path) if path.len() > 1 => {
            Some(RowKey::Block(path[..path.len() - 1].to_vec()))
        }
        _ => None,
    }
}

/// The blocks listed in the row of `parent`, in order.
fn children_of(tree: FileTree, parent: &RowKey) -> Vec<Uuid> {
    tree.outline().with_untracked(|outline| {
        outline
            .iter()
            .filter(|row| container_key(&row.key).as_ref() == Some(parent))
            .filter_map(|row| row.id)
            .collect()
    })
}

/// What dropping the rows carried does at each place, as the rows are now and as `action` says, where
/// it changes anything. A place among the children of a folder that keeps no order, or is shown
/// sorted, is into that folder.
fn places(
    tools: RowTools,
    above: Memo<HashSet<Uuid>>,
    Carried(carried): Carried,
    action: impl Fn() -> DropAction,
) -> impl Fn(&RowDrop<RowKey>) -> Option<RowDrop<RowKey>> {
    let RowTools { editor, tree, .. } = tools;
    let moved: Vec<Uuid> = carried.iter().map(|row| row.id).collect();
    let listed = RefCell::new(None::<(RowKey, Rc<Vec<Uuid>>)>);
    // Asked of one folder after another as the pointer goes over the rows of each.
    let listed_in = move |parent: &RowKey| {
        let mut held = listed.borrow_mut();
        match &*held {
            Some((of, listed)) if of == parent => Rc::clone(listed),
            _ => {
                let listed = Rc::new(children_of(tree, parent));
                *held = Some((parent.clone(), Rc::clone(&listed)));
                listed
            }
        }
    };
    move |drop| {
        let action = action();
        let folder = tree.find(&parent_of(tree, drop)?)?;
        let (id, place) = folder.id.zip(folder.as_place())?;
        let lists = |block: Uuid| {
            let holds = editor.info(id).get();
            holds.is_some_and(|holds| holds.references.contains(&block))
        };
        let there = |row: &CarriedRow| match action {
            DropAction::Copy => false,
            DropAction::Reference => lists(row.id),
            DropAction::Move => row.source == place,
        };
        // Not into itself, nor a block into what is in it, where a link to it may lie.
        let may = |row: &CarriedRow| {
            let links = match action {
                DropAction::Copy => false,
                DropAction::Reference => true,
                DropAction::Move => row.is_reference,
            };
            let within =
                || holds(&folder.key, row.id) || above.with(|above| above.contains(&row.id));
            // Unfiled lists nothing, so a block only moves there.
            let takes = place != BlockParent::Unfiled || (action == DropAction::Move && !links);
            folder.can_add && takes && row.id != id && (links || !within()) && !there(row)
        };
        let after = match drop {
            RowDrop::Among { after, .. }
                if folder.orders_children && matches!(folder.key, RowKey::Block(_)) =>
            {
                after
            }
            _ => {
                let into =
                    carried.iter().any(may) && carried.iter().all(|row| may(row) || there(row));
                return into.then_some(RowDrop::Into(folder.key));
            }
        };
        let stays = |row: &CarriedRow| match action {
            DropAction::Copy => false,
            DropAction::Reference => there(row),
            DropAction::Move => row.is_child_of(&folder.key),
        };
        if !(carried.iter()).all(|row| row.can_reorder && (stays(row) || may(row))) {
            return None;
        }
        if carried.iter().all(stays) {
            let listed = listed_in(&folder.key);
            let after = place_after(&listed, &moved, block_after(tree, after.as_ref()));
            let mut placed = Vec::clone(&listed);
            placed.retain(|block| !moved.contains(block));
            let at = after.map_or(0, |after| {
                let before = placed.iter().position(|block| *block == after);
                before.map_or(placed.len(), |before| before + 1)
            });
            placed.splice(at..at, moved.iter().copied());
            if placed == *listed {
                return None;
            }
        }
        Some(drop.clone())
    }
}

/// The block of `listed` that what goes after `after` is after, once those `moved` are gone.
fn place_after(listed: &[Uuid], moved: &[Uuid], after: Option<Uuid>) -> Option<Uuid> {
    let after = after?;
    if !moved.contains(&after) {
        return Some(after);
    }
    let at = listed.iter().position(|block| *block == after)?;
    let before = listed[..at].iter().rev();
    before.copied().find(|block| !moved.contains(block))
}

/// The block a place among a container's children is after, if any.
fn block_after(tree: FileTree, after: Option<&RowKey>) -> Option<Uuid> {
    let row = tree.find(after?)?;
    row.id.filter(|_| matches!(row.key, RowKey::Block(_)))
}

/// The row of the container a drop goes into.
fn parent_of(tree: FileTree, drop: &RowDrop<RowKey>) -> Option<RowKey> {
    match drop {
        RowDrop::Into(parent) => Some(parent.clone()),
        RowDrop::Among { parent, .. } => parent.clone().or_else(|| tree.root()),
    }
}

/// Where something was dropped, which holds also once the rows it was dropped among are gone.
#[derive(Clone)]
struct Landing {
    parent: RowKey,
    folder: Uuid,
    /// The folder, as the place of what it holds.
    place: BlockParent,
    /// The block it goes after, or first, among the folder's children; none for one just put into it.
    among: Option<Option<Uuid>>,
}

impl Landing {
    fn of(tree: FileTree, drop: RowDrop<RowKey>) -> Option<Self> {
        let row = tree.find(&parent_of(tree, &drop)?)?;
        Some(Self {
            folder: row.id?,
            place: row.as_place()?,
            parent: row.key,
            among: match drop {
                RowDrop::Into(_) => None,
                RowDrop::Among { after, .. } => Some(block_after(tree, after.as_ref())),
            },
        })
    }
}

/// Puts the rows carried where they were dropped (`places`), one after the other: `put` puts one
/// into the folder it is not in yet. Where the rows no longer show the place it was among, it is only
/// put into the folder. What moved to another folder is told.
fn land(
    tools: RowTools,
    Carried(carried): Carried,
    landing: Landing,
    action: DropAction,
    put: impl Fn(&CarriedRow, Uuid) -> Uuid,
) {
    let RowTools {
        editor,
        tree,
        history,
        ..
    } = tools;
    let Landing {
        parent,
        folder,
        place,
        among,
    } = landing;
    let moved: Vec<Uuid> = carried.iter().map(|row| row.id).collect();
    // As the moves and reorders before each leave them.
    let mut listed = children_of(tree, &parent);
    let shows = |after: &Option<Uuid>| {
        tree.find(&parent).is_some() && after.is_none_or(|after| listed.contains(&after))
    };
    let among = among.filter(shows);
    let mut after = among.and_then(|after| place_after(&listed, &moved, after));
    let mut changes = Vec::new();
    let leaves = |row: &&CarriedRow| row.source != place;
    let left: Vec<&String> = carried
        .iter()
        .filter(leaves)
        .map(|row| &row.label)
        .collect();
    let named = called(left.iter().copied());
    let moves = action == DropAction::Move && !left.is_empty();
    for row in &carried {
        let there = match action {
            DropAction::Copy => false,
            DropAction::Reference => listed.contains(&row.id),
            DropAction::Move if among.is_some() => row.is_child_of(&parent),
            DropAction::Move => row.source == place,
        };
        if !there {
            changes.push(put(row, folder));
            listed.push(row.id);
        }
        if among.is_some() {
            let at = listed.iter().position(|block| *block == row.id);
            let from = at.and_then(|at| listed[..at].last().copied());
            changes.push(editor.reorder_block(row.id, folder, from, after));
            listed.retain(|block| *block != row.id);
            let place = listed.iter().position(|block| Some(*block) == after);
            listed.insert(place.map_or(0, |place| place + 1), row.id);
            after = Some(row.id);
        }
    }
    match tree.find(&parent).filter(|_| moves) {
        Some(into) => history.did(Done {
            changes,
            said: moved_to(&named, &into.label),
        }),
        None => history.changed(changes),
    }
}

/// What a release would do with the rows carried over the files: how many there are, and where they
/// move to another folder, which, and how many people that shares them with.
#[component]
fn CarriedNote(tools: RowTools, carried: Carried) -> NodeId {
    let RowTools {
        editor,
        tree,
        collection,
        ..
    } = tools;
    let Carried(carried) = carried;
    let count = carried.len();
    let carried = store(carried);
    // By the folder alone: the places among its children are all the same to it.
    let place = create_memo(move || {
        let into = tree.find(&parent_of(tree, &collection.get().over()?)?)?;
        let (folder, place) = into.id.zip(into.as_place())?;
        let leaves = |row: &CarriedRow| row.source != place;
        let moves = carried.with(|carried| carried.iter().any(leaves));
        moves.then_some((folder, into.label))
    });
    let asked = create_memo(move || {
        let (folder, _) = place.get()?;
        let moved = |row: &CarriedRow| MovedBlock {
            block_id: row.id,
            from: row.source,
            linked: row.is_reference,
        };
        Some((
            carried.with(|carried| carried.iter().map(moved).collect()),
            folder,
        ))
    });
    let gaining = use_gaining(editor, asked);
    let unknown = create_memo(move || gaining.get() == Gaining::Unknown);
    let goes = create_memo(move || {
        let (_, name) = place.get()?;
        Some(gaining.get().move_to(&name))
    });
    let goes_to = create_memo(move || goes.get().unwrap_or_default());
    let said = move || count > 1 || goes.with(Option::is_some);
    view! {
        <List spacing=Space::None>
            <Show value={said}>
                <Bubble @test_id={"file-tree.carried"}>
                    <List spacing=Space::None align=Align::Start>
                        {(count > 1).then(|| view! {
                            <Text style=TextStyle::CAPTION>{format!("{count} blocks")}</Text>
                        })}
                        <Show value={move || goes.with(Option::is_some)}>
                            <Text @test_id={"file-tree.goes"}>{goes_to}</Text>
                        </Show>
                        <Show value={unknown}>
                            <Text style=TextStyle::CAPTION>{CANNOT_TELL}</Text>
                        </Show>
                    </List>
                </Bubble>
            </Show>
        </List>
    }
}

fn row_rect(collection: CollectionApi<RowKey>, key: &RowKey) -> Option<Rect> {
    let row = collection.entry_node(key)?;
    window_rect(row)
}

#[derive(Clone, Copy)]
pub(crate) struct Picker {
    inner: Stored<PickerInner>,
}

type Picked = std::rc::Rc<dyn Fn(be_sdk_beui::PickedBlock, BlockParent)>;

struct PickerInner {
    picked: Picked,
    collection: ComponentRef<CollectionApi<RowKey>>,
}

impl Picker {
    /// Opens New, which makes and links in `place`.
    pub(crate) fn open(
        &self,
        editor: Editor,
        place: BlockParent,
        anchor: impl Into<be_sdk_beui::PickAnchor>,
    ) {
        let picked = std::rc::Rc::clone(&self.inner.value().picked);
        editor.pick_block(
            BlockFilter {
                purpose: PickPurpose::New(place),
                ..BlockFilter::default()
            },
            anchor,
            move |block| picked(block, place),
        );
    }

    pub(crate) fn row_anchor(&self, key: &RowKey) -> Option<Rect> {
        let collection = self.inner.try_value()?.collection.try_get()?;
        row_rect(collection, key)
    }
}

fn picker(
    editor: Editor,
    sidebar: Memo<bool>,
    renaming: Renaming,
    history: History,
    collection: ComponentRef<CollectionApi<RowKey>>,
) -> Picker {
    // But for the sidebar the block opens in the page's place, so its row cannot be renamed where it
    // shows: a name field left open there would come back with the page and take the first
    // tap on it. It is named from its own title instead. A container (a folder) opens
    // nothing, so it is named in place there too.
    let picked: Picked = std::rc::Rc::new(move |picked, place| {
        let block_type = picked.block_type;
        // One linked lies elsewhere: it is added where the picker was asked for.
        let into = picked.placed.unwrap_or(place);
        let container = editor.block_types().get().press(block_type) == Press::Zoom;
        if picked.wants_a_name() && (container || sidebar.get_untracked()) {
            renaming.rename_when_shown(picked.block_id, into.block());
        }
        // One the picker put there stays, and is taken back by deleting it, while it is there.
        let change = editor.place_block(picked.block_id, block_type, into, picked.linked);
        history.changed(vec![change]);
        if !container {
            editor.open(OpenRequest {
                via: into.block(),
                ..OpenRequest::of(picked.block_id, block_type)
            });
        }
    });
    Picker {
        inner: store(PickerInner { picked, collection }),
    }
}

pub(crate) fn leavable(editor: Editor, row: Memo<Option<Row>>) -> Memo<bool> {
    let role = editor.role().signal();
    create_memo(move || {
        role.get() != Some(AccountRole::Administrator) && row.get().is_some_and(|row| row.can_leave)
    })
}

#[derive(Clone, PartialEq)]
struct Found {
    keys: Vec<RowKey>,
    hits: usize,
    /// The first whose own name matches and that opens.
    first: Option<RowKey>,
}

/// What is looked for of what is typed.
fn filter_of(query: &str) -> String {
    query.trim().to_lowercase()
}

fn filtered(tree: FileTree, keys: Memo<Vec<RowKey>>, filter: &str) -> Found {
    let keys = keys.get();
    if filter.is_empty() {
        return Found {
            keys,
            hits: 0,
            first: None,
        };
    }
    let mut kept = HashSet::default();
    let mut above: Vec<(usize, &RowKey)> = Vec::new();
    let mut hits = 0;
    let mut first = None;
    // The filter is over the files, which the tabs shown last are some of.
    let recent = |key: &RowKey| matches!(key, RowKey::Recent | RowKey::RecentTab(_));
    for key in keys.iter().filter(|key| !recent(key)) {
        let Some(row) = tree.find(key) else {
            continue;
        };
        while above.last().is_some_and(|(depth, _)| *depth >= row.depth) {
            above.pop();
        }
        if (row.id.is_some() || row.section) && row.label.to_lowercase().contains(filter) {
            hits += 1;
            let opens =
                row.id.is_some() && (row.access.can_join() || matches!(key, RowKey::Offer(_)));
            if opens {
                first.get_or_insert_with(|| key.clone());
            }
            kept.insert(key);
            kept.extend(above.iter().map(|(_, key)| *key));
        }
        above.push((row.depth, key));
    }
    let kept = keys.iter().filter(|key| kept.contains(key)).cloned();
    Found {
        keys: kept.collect(),
        hits,
        first,
    }
}

fn matched(label: &str, filter: &str) -> Option<(usize, usize)> {
    if filter.is_empty() || label.to_lowercase().len() != label.len() {
        return None;
    }
    let start = label.to_lowercase().find(filter)?;
    let end = start + filter.len();
    (label.is_char_boundary(start) && label.is_char_boundary(end)).then_some((start, end))
}

fn highlighted(
    label: Memo<String>,
    filter: Memo<String>,
) -> (Memo<String>, Memo<String>, Memo<String>) {
    let parts = create_memo(move || {
        let label = label.get();
        match filter.with(|filter| matched(&label, filter)) {
            Some((start, end)) => (
                label[..start].to_owned(),
                label[start..end].to_owned(),
                label[end..].to_owned(),
            ),
            None => (label, String::new(), String::new()),
        }
    });
    (
        create_memo(move || parts.get().0),
        create_memo(move || parts.get().1),
        create_memo(move || parts.get().2),
    )
}
