//! Where blocks can be moved to: every place one may add to, as a tree that says where they are now.
//! One is chosen first, so that the button says where it moves them and who gains access by it.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::icons::{ICON_CHECK, ICON_FOLDER, ICON_FOLDER_PLUS};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Overflow, TextAlign, Vec2};
use be_sdk_beui::block_menu::rename_block;
use be_sdk_beui::moving::{CANNOT_TELL, Gaining, use_gaining};
use be_sdk_beui::{
    BlockParent, BlockQuery, LiveExt, MovedBlock, NamedBlock, NewBlock, PickPurpose, Search,
    block_icon_color, label_glyph, sections,
};
use be_type_workspace::FolderContent;
use beui::{Align, Direction};
use uuid::Uuid;

use super::model::{Found, Pick, PickAction};
use super::picking::Picker;
use super::view::{Act, Head, LISTING};

pub(crate) const PLACES_SIZE: Vec2 = Vec2::new(440.0, 520.0);
const MOST: u32 = 2_000;
const NEW_FOLDER: &str = "New folder";

/// A place the blocks may go to, or one that such a place lies in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) id: Uuid,
    pub(crate) name: String,
    pub(crate) block_type: Uuid,
    pub(crate) depth: usize,
    /// One of the blocks to be moved is in it.
    pub(crate) here: bool,
    pub(crate) can_add: bool,
}

/// The places among `named` that `moved` may go to, each after the one it lies in: first those of
/// `workspaces` in their order, then what is shared with the account alone, each by name.
pub(crate) fn places(
    named: &[NamedBlock],
    workspaces: &[Uuid],
    moved: &[MovedBlock],
) -> Vec<Place> {
    let known: HashSet<Uuid> = named.iter().map(|place| place.block_id).collect();
    let mut inside: HashMap<Uuid, Vec<&NamedBlock>> = HashMap::new();
    let mut top = Vec::new();
    for place in named {
        match place.parent {
            Some(BlockParent::Block(parent)) if known.contains(&parent) => {
                inside.entry(parent).or_default().push(place);
            }
            // Another person's own files, and what lies in them.
            Some(BlockParent::Root) if !workspaces.contains(&place.block_id) => {}
            // In the blocks that are moved, which go nowhere within themselves.
            Some(BlockParent::Block(parent)) if moved.iter().any(|it| it.block_id == parent) => {}
            _ => top.push(place),
        }
    }
    let by_name = |places: &mut Vec<&NamedBlock>| {
        places.sort_by_cached_key(|place| (place.name.to_lowercase(), place.block_id));
    };
    inside.values_mut().for_each(by_name);
    by_name(&mut top);
    let order = |place: &&NamedBlock| workspaces.iter().position(|it| *it == place.block_id);
    top.sort_by_key(|place| order(place).unwrap_or(workspaces.len()));
    let mut found = Vec::new();
    // The places above the next one, which show only where one within them can be added to.
    let mut next: Vec<(usize, &NamedBlock)> = top.into_iter().rev().map(|it| (0, it)).collect();
    while let Some((depth, place)) = next.pop() {
        let id = place.block_id;
        if moved.iter().any(|it| it.block_id == id) {
            continue;
        }
        leave_out(&mut found, depth);
        found.push(Place {
            id,
            name: place.name.clone(),
            block_type: place.block_type,
            depth,
            here: moved.iter().any(|it| it.from == BlockParent::Block(id)),
            can_add: place.can_edit,
        });
        let within = inside.remove(&id).unwrap_or_default();
        next.extend(within.into_iter().rev().map(|it| (depth + 1, it)));
    }
    leave_out(&mut found, 0);
    found
}

/// Takes out the last places that nothing can be added to, as one follows at `depth` or none does.
fn leave_out(found: &mut Vec<Place>, depth: usize) {
    while found
        .last()
        .is_some_and(|last| !last.can_add && last.depth >= depth)
    {
        found.pop();
    }
}

impl Picker {
    pub(crate) fn search_places(&self, moved: &[MovedBlock]) -> Search {
        Search {
            types: self.types().containers(),
            except: moved.iter().map(|block| block.block_id).collect(),
            most: MOST,
            ..Search::default()
        }
    }

    fn workspaces(&self) -> Vec<Uuid> {
        let editor = self.editor();
        let roots = editor.blocks(BlockQuery::Roots).get().unwrap_or_default();
        let (organization, account) = (editor.organization_id(), editor.account_id());
        let workspaces = sections::workspaces(roots, organization, account, &*self.types());
        workspaces.into_iter().map(|block| block.id).collect()
    }
}

#[component]
pub(crate) fn PlacesPage(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> NodeId {
    let editor = picker.editor();
    let moved = create_memo(move || {
        held.with(
            |held| match held.as_ref().map(|held| &held.filter.purpose) {
                Some(PickPurpose::Move(moved)) => moved.clone(),
                _ => Vec::new(),
            },
        )
    });
    let found = create_memo(move || {
        // None are known while the apps load, and one of no types is of them all.
        let search = moved.with(|moved| picker.search_places(moved));
        let known = !search.types.is_empty();
        known.then(|| editor.search(search).get()).flatten()
    });
    // The folders made here, until the places say them.
    let made = create_signal(Vec::<NamedBlock>::new());
    let listed = create_memo(move || {
        let mut named = found.with(|found| {
            found
                .as_ref()
                .map_or_else(Vec::new, |found| found.names.clone())
        });
        made.with(|made| {
            for folder in made {
                if named.iter().all(|it| it.block_id != folder.block_id) {
                    let info = picker.info(folder.block_id);
                    let name = info.and_then(|info| info.name());
                    named.push(NamedBlock {
                        name: name.unwrap_or_else(|| folder.name.clone()),
                        ..folder.clone()
                    });
                }
            }
        });
        let workspaces = picker.workspaces();
        moved.with(|moved| places(&named, &workspaces, moved))
    });
    let chosen = create_signal(None::<Uuid>);
    let place = create_memo(move || {
        let chosen = chosen.get()?;
        listed.with(|listed| listed.iter().find(|place| place.id == chosen).cloned())
    });
    let naming = create_signal(None::<Uuid>);
    let gaining = use_gaining(
        editor,
        create_memo(move || {
            // Who views a folder made here is who views what it is in, as it is made.
            let place = made.with(|made| {
                let mut at = chosen.get()?;
                while let Some(folder) = made.iter().find(|folder| folder.block_id == at) {
                    at = folder.parent.and_then(BlockParent::block)?;
                }
                Some(at)
            })?;
            Some((moved.get(), place))
        }),
    );
    let asks_long = create_signal(false);
    let grace = create_timer(move || {
        asks_long.set(true);
        None::<Duration>
    });
    create_effect(move || {
        asks_long.set(false);
        match gaining.get() {
            Gaining::Asking => grace.start(LOADING_GRACE),
            _ => grace.stop(),
        }
    });
    let stays = create_memo(move || {
        let place = chosen.get().map(BlockParent::Block);
        place.is_none_or(|place| moved.with(|moved| moved.iter().all(|it| it.from == place)))
    });
    let confirm = move || {
        if stays.get_untracked() || gaining.get_untracked() == Gaining::Asking {
            return;
        }
        if let Some(place) = place.get_untracked() {
            act.call(PickAction::Choose(Found {
                id: place.id,
                block_type: place.block_type,
                name: place.name,
                at: None,
            }));
        }
    };
    let new_folder = move || {
        let Some(place) = place.get_untracked() else {
            return;
        };
        let parent = BlockParent::Block(place.id);
        let pick = held.get_untracked();
        if pick.is_none_or(|pick| pick.busy() || picker.refuses(&pick, place.id)) {
            return;
        }
        let folder = NewBlock::of(&FolderContent::default(), parent).named(NEW_FOLDER);
        // In its place as it is made, so that it never looks deleted (`create_placed`).
        let id = editor.create_block(folder);
        let block_type = FolderContent::CONTENT_TYPE;
        editor.place_block(id, block_type, parent, false);
        made.update(|made| {
            made.push(NamedBlock {
                block_id: id,
                block_type,
                name: NEW_FOLDER.to_owned(),
                parent: Some(parent),
                folders: Vec::new(),
                can_edit: true,
            });
        });
        chosen.set(Some(id));
        naming.set(Some(id));
    };
    let title = create_memo(move || {
        moved.with(|moved| match &moved[..] {
            [block] => {
                let info = picker.info(block.block_id);
                let name = info.map(|info| info.label(&*picker.types()).name);
                name.map_or_else(
                    || "Move".to_owned(),
                    |name| format!("Move \u{201c}{name}\u{201d}"),
                )
            }
            moved => format!("Move {} blocks", moved.len()),
        })
    });
    let told = create_memo(move || {
        let (listing, more) = found.with(|found| {
            let found = found.as_ref();
            (
                found.is_none_or(|found| found.listing),
                found.is_some_and(|found| found.more),
            )
        });
        match gaining.get() {
            Gaining::Unknown => CANNOT_TELL.to_owned(),
            Gaining::Asking if asks_long.get() => "Looking up who gains access\u{2026}".to_owned(),
            _ if listing => LISTING.to_owned(),
            _ if more => format!("Only the first {MOST} places are shown."),
            _ if listed.with(Vec::is_empty) => "There is nowhere you may move it to.".to_owned(),
            _ => String::new(),
        }
    });
    let moves = create_memo(move || {
        place.with(|place| match place {
            Some(place) => gaining.get().move_to(&place.name),
            None => "Move".to_owned(),
        })
    });
    view! {
        <List spacing=Space::Md>
            <Head title back={None} act />
            <ListItem grow=1.0>
                <PlaceTree
                    picker
                    listed
                    chosen
                    naming
                    confirm
                    on_edit={move |id: Uuid| {
                        // Only a folder made here is named here.
                        if made.with_untracked(|made| made.iter().any(|it| it.block_id == id)) {
                            naming.set(Some(id));
                        }
                    }}
                    on_named={move |(id, name): (Uuid, String)| {
                        // Undone with the folder, so nothing is told.
                        rename_block(editor, id, &name);
                    }}
                />
            </ListItem>
            <Show value={move || !told.with(String::is_empty)}>
                <Text style=TextStyle::CAPTION @test_id="picker.told">{told}</Text>
            </Show>
            // How many people gain access is never cut off: the button goes on a row of its own then.
            <List direction=Direction::Horizontal wrap=true spacing=Space::Sm>
                <Button
                    label=NEW_FOLDER
                    glyph=ICON_FOLDER_PLUS
                    disabled={move || place.with(Option::is_none)}
                    @test_id="picker.places.folder"
                    on_click={new_folder}
                />
                <ListItem grow=1.0>
                    <Button
                        label={moves}
                        role=ButtonRole::Primary
                        wide=true
                        disabled={move || stays.get() || gaining.get() == Gaining::Asking}
                        @test_id="picker.places.move"
                        on_click={confirm}
                    />
                </ListItem>
            </List>
        </List>
    }
}

/// The places as a tree, all of it open: a press chooses one, and a second on the one chosen moves
/// the blocks there.
#[component]
fn PlaceTree(
    picker: Picker,
    listed: Memo<Vec<Place>>,
    chosen: Signal<Option<Uuid>>,
    naming: Signal<Option<Uuid>>,
    confirm: Callback<()>,
    on_edit: Callback<Uuid>,
    on_named: Callback<(Uuid, String)>,
) -> NodeId {
    let find =
        move |id: Uuid| listed.with(|listed| listed.iter().find(|place| place.id == id).cloned());
    let tree = ComponentRef::<CollectionApi<Uuid>>::new();
    // It opens at where the blocks are.
    let here = create_memo(move || {
        listed.with(|listed| {
            let here = listed.iter().find(|place| place.here);
            here.or(listed.first()).map(|place| place.id)
        })
    });
    let opened = store(std::cell::Cell::new(false));
    create_effect(move || {
        if let Some(here) = here.get()
            && !opened.with(|opened| opened.replace(true))
        {
            after_input(move || {
                if let Some(tree) = tree.try_get() {
                    tree.keep_in_view(&here);
                    tree.focus(here);
                }
            });
        }
    });
    let done = move |id: Uuid| {
        naming.set(None);
        if let Some(tree) = tree.try_get() {
            tree.focus(id);
        }
    };
    view! {
        <Collection
            api={tree}
            label="Places"
            item={move |id: Uuid| {
                let place = find(id);
                CollectionItem {
                    description: match place.as_ref().is_some_and(|place| place.here) {
                        true => HERE.to_owned(),
                        false => String::new(),
                    },
                    disabled: place.as_ref().is_some_and(|place| !place.can_add),
                    label: place.map(|place| place.name).unwrap_or_default(),
                    ..CollectionItem::default()
                }
            }}
            current={chosen}
            editing={naming}
            on_open={move |open: CollectionOpen<Uuid>| {
                let again = chosen.get_untracked() == Some(open.key);
                chosen.set(Some(open.key));
                if again && open.clicks != 1 {
                    confirm.call(());
                }
            }}
            on_edit
            on_rename={move |(id, name): (Uuid, String)| {
                on_named.call((id, name));
                done(id);
            }}
            on_cancel_edit={done}
        >
            <CollectionTree
                keys={move || listed.with(|listed| listed.iter().map(|it| it.id).collect::<Vec<_>>())}
                size=TreeSize::Comfortable
                depth={move |id: Uuid| find(id).map_or(0, |place| place.depth)}
                entry_test_id={|id: Uuid| format!("picker.places.{id}")}
                leading={move |entry: CollectionEntryHandle<Uuid>| view! {
                    <PlaceIcon picker id={entry.key} />
                }}
            >|entry: CollectionEntryHandle<Uuid>| {
                let place = create_memo(move || find(entry.key.get()));
                let name = create_memo(move || place.get().map(|it| it.name).unwrap_or_default());
                view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                        <ListItem grow=1.0>
                            <Text overflow=Overflow::Ellipsis>{name}</Text>
                        </ListItem>
                        <Show
                            value={move || place.with(|it| it.as_ref().is_some_and(|it| it.here))}
                        >
                            <Text style=TextStyle::CAPTION>{HERE}</Text>
                        </Show>
                        <Show value={move || chosen.get() == Some(entry.key.get())}>
                            <Text color=TextColor::Accent>
                                <Icon glyph=ICON_CHECK />
                            </Text>
                        </Show>
                    </List>
                }
            }</CollectionTree>
        </Collection>
    }
}

const HERE: &str = "Here now";

/// The place's icon, as it looks in its folder.
#[component]
fn PlaceIcon(picker: Picker, id: Memo<Uuid>) -> Children<ListItem> {
    let info = create_memo(move || picker.info(id.get()));
    let theme = use_theme();
    let color = create_memo(move || {
        let own = info.with(|info| {
            let kind = info.as_ref()?.block_type;
            picker.types().color(kind)
        });
        block_icon_color(&theme, own)
    });
    let glyph = create_memo(move || {
        info.with(|info| label_glyph(&info.as_ref()?.label(&*picker.types())))
            .unwrap_or(ICON_FOLDER)
    });
    Children::from([into_segment(view! {
        <Text color align=TextAlign::Center>
            <Icon glyph />
        </Text>
    })])
}
