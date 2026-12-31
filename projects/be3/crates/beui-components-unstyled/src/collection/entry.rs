use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::rc::Rc;

use accesskit::Role;

use super::drops::{DraggedRow, Held};
use super::selection::SelectingItems;
use super::{Arrangement, CollectionItem, CollectionRoot, commanded};
use crate::button::{Button, ButtonHandle, Opens};
use crate::layer_stack::on_back;
use crate::menu_popup::{Menu, MenuPopup};
use crate::parting::PartingEntry;
use crate::roving::{
    CompositeEntry, CompositeEntryHandle, ItemContextMenu, ItemMenu, ItemsWhile, WithMenu, menu_of,
};
use crate::text_input::{TextInput, TextInputHandle};
use crate::{TextAreaGeometry, TextRowHandle};
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::KeyPhase;
use beui_view::types::{BackGesture, CursorIcon, Key, KeyPress, Modifiers, PointerPress};

/// What an entry's face is drawn from, in every arrangement: signals all, as an entry in a list that
/// builds only the rows in view shows one item after another.
pub struct CollectionEntryHandle<K: 'static> {
    pub key: Memo<K>,
    pub item: Memo<CollectionItem>,
    /// How many others it is beneath.
    pub depth: Memo<usize>,
    /// Whether it is selected, or the one highlighted.
    pub selected: Memo<bool>,
    /// Whether this is the item that is open.
    pub current: Memo<bool>,
    /// Whether the item that is open is beneath this one, with no entry of its own shown.
    pub buries_current: Memo<bool>,
    /// Whether a drop would put what is carried into this item.
    pub landing: Memo<bool>,
    pub focused: ReadSignal<bool>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    /// Whether its name is being edited, in the [`CollectionEntryRename`] the face then places.
    pub editing: Memo<bool>,
    /// Whether it has a menu, for a [`CollectionEntryMenuButton`].
    pub has_menu: bool,
}

impl<K> Clone for CollectionEntryHandle<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for CollectionEntryHandle<K> {}

/// What the parts of the entry around them act on.
#[derive(Clone, Copy)]
pub(super) struct CollectionEntryRoot {
    pub(super) item: Memo<CollectionItem>,
    pub(super) toggle: Callback<()>,
    click: Callback<PointerPress>,
    open_beside: Callback<()>,
    editing: Memo<bool>,
    /// Whether the press under way dragged the entry, so its release is no click.
    dragged: StoredCell<bool>,
    hovered: Signal<bool>,
    active: Signal<bool>,
    /// Told as the field for its name takes the keyboard.
    naming: Callback<()>,
    finish: Callback<Finish>,
    has_menu: bool,
}

impl CollectionEntryRoot {
    pub(super) fn of(part: &str) -> Self {
        use_context::<Self>()
            .unwrap_or_else(|| panic!("a `{part}` is placed in a `CollectionEntry`"))
    }
}

enum Finish {
    Commit(String),
    Leave(String),
    Cancel,
}

/// One item of the arrangement it is placed in, by its key: one Tab stop among them all, at the
/// focused entry (the current one, else the first). A press selects only where its face places a
/// [`CollectionEntryArea`]; elsewhere it moves the focus alone.
///
/// A `VirtualList` hands its row one key after another, and `face` stays built for all of one kind:
/// headings or not, with a menu or without. What a face keeps that is neither its handle's nor
/// derived from it starts anew in `on_handed_on`.
#[component]
pub fn CollectionEntry<K>(
    entry_key: Prop<K>,
    #[prop(children)] face: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let root = CollectionRoot::<K>::of("CollectionEntry");
    let arrangement = root
        .arranged
        .get_untracked()
        .expect("a `CollectionEntry` is placed in an arrangement of its `Collection`");
    let named = entry_key.clone();
    let key = create_memo(move || named.get());
    let item = create_memo(move || Rc::new(root.item.call(key.get())));
    let built = match &entry_key {
        Prop::Static(_) => view! {
            <KeyedEntry root arrangement key item face />
        },
        Prop::Dynamic(_) => {
            let kind = create_memo(move || {
                let heading = item.with(|item| item.heading);
                (heading, key.with(|key| menu_of(root.menu, key).is_some()))
            });
            view! {
                <List spacing=0.0>
                    <Dynamic value={kind}>|of: (bool, bool)| {
                        // A face is asked about no item of another kind, however late it is taken away.
                        let key = while_of(key, move || kind.get() == of);
                        let item = while_of(item, move || kind.get() == of);
                        view! {
                            <KeyedEntry root arrangement key item face />
                        }
                    }</Dynamic>
                </List>
            }
        }
    };
    match arrangement.parting {
        None => built,
        Some(parting) => view! {
            <PartingEntry parting item={entry_key}>{built}</PartingEntry>
        },
    }
}

/// What `value` is while `holds`, and what it last was then.
fn while_of<T: Clone + PartialEq + 'static>(
    value: Memo<T>,
    holds: impl Fn() -> bool + 'static,
) -> Memo<T> {
    let last = RefCell::new(value.get_untracked());
    create_memo(move || {
        if holds() {
            last.replace(value.get());
        }
        last.borrow().clone()
    })
}

/// What is said of an entry's item elsewhere than in it.
#[derive(PartialEq)]
struct Flags {
    chosen: bool,
    highlighted: bool,
    current: bool,
    buries_current: bool,
    landing: bool,
    editing: bool,
}

/// The entry of one key after another of a kind, with the item of each.
#[component]
fn KeyedEntry<K>(
    root: CollectionRoot<K>,
    arrangement: Arrangement<K>,
    key: Memo<K>,
    item: Memo<Rc<CollectionItem>>,
    face: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let item = create_memo(move || item.with(|item| CollectionItem::clone(item)));
    let flags = create_memo(move || {
        key.with(|key| {
            let named = Some(key.clone());
            Flags {
                chosen: root.chosen.is_selected(key),
                highlighted: root.highlighted.is_selected(&named),
                current: root.opened.is_selected(&named),
                buries_current: arrangement.buried.is_selected(&named),
                landing: arrangement.landing.is_selected(&named),
                editing: root.editing.is_selected(&named),
            }
        })
    });
    let flag = move |read: fn(&Flags) -> bool| create_memo(move || flags.with(read));
    let current = flag(|flags| flags.current);
    let editing = flag(|flags| flags.editing);
    let disabled = create_memo(move || item.with(|item| item.disabled));
    let selected = create_memo(move || flags.with(|flags| flags.chosen) && !disabled.get());
    let click = Callback::new(move |press: PointerPress| {
        if !disabled.get_untracked() {
            root.click(&key.get_untracked(), press.clicks, press.modifiers);
        }
    });
    let open_beside = Callback::new(move |()| {
        if !disabled.get_untracked() {
            root.open(&key.get_untracked(), 1, true);
        }
    });
    let toggle = Callback::new(move |()| {
        let key = key.get_untracked();
        // What is beneath a disabled one can still be looked at.
        if !disabled.get_untracked() {
            root.focus(key.clone());
        }
        let item = item.get_untracked();
        if let Some(tree) = arrangement.beneath.filter(|_| item.expandable) {
            tree.on_expand.call((key, !item.expanded));
        }
    });
    // Its name being typed, it stays where it is: a drag there selects the text.
    let lift = root.drag.map(|drag| {
        Func::new(
            move |()| match editing.get_untracked() || disabled.get_untracked() {
                true => None,
                false => untrack(|| root.lift(drag, &key.get_untracked())),
            },
        )
    });
    let dragged = StoredCell::new(false);
    let (hovered, active) = (create_signal(false), create_signal(false));
    // Not to be selected with others.
    let plain = create_memo(move || item.with(|item| item.disabled || item.heading));
    let menu = menu_of(root.menu, &key.get_untracked()).map(|menu| ItemContextMenu {
        // Of the item it is as the menu opens.
        items: ItemMenu::new(move || {
            menu_of(root.menu, &key.get_untracked())
                .map_or_else(Children::default, |menu| menu.items.build())
        }),
        ..menu
    });
    let menu = menu.map(|menu| match root.many {
        false => menu,
        true => ItemContextMenu {
            items: ItemMenu::new(move || {
                let select = Callback::new(move |()| root.hold(&key.get_untracked()));
                match plain.get_untracked() {
                    true => menu.items.build(),
                    false => view! {
                        <SelectingItems selecting={root.selecting} select menu={menu.items} />
                    },
                }
            }),
            ..menu
        },
    });
    let has_menu = menu.is_some();
    provide_context(CollectionEntryRoot {
        item,
        toggle,
        click,
        open_beside,
        editing,
        dragged,
        hovered,
        active,
        naming: Callback::new(move |()| arrangement.roving.focus(None)),
        finish: Callback::new(move |finish| finish_edit(root, &key.get_untracked(), item, finish)),
        has_menu,
    });
    let held = match (root.many, has_menu) {
        (true, _) => Held::Selects {
            can: create_memo(move || !editing.get() && !plain.get()),
            held: Callback::new(move |()| root.hold(&key.get_untracked())),
        },
        (false, true) => Held::OpensMenu,
        (false, false) => Held::Lifts,
    };
    let beneath = arrangement.beneath;
    let tree = beneath.is_some();
    let depth = create_memo(move || beneath.map_or(0, |tree| tree.depth.call(key.get())));
    let roving = arrangement.roving;
    view! {
        <DraggedRow lift held across={arrangement.across} dragged>
            <CompositeEntry
                roving
                item_key={key}
                role={match tree {
                    true => Role::TreeItem,
                    false => Role::ListBoxOption,
                }}
                label={move || item.with(|item| item.label.clone())}
                description={move || item.with(|item| item.description.clone())}
                selected={move || Some(selected.get())}
                current
                expanded={move || item.with(|item| item.expandable.then_some(item.expanded))}
                level={move || tree.then(|| depth.get() + 1)}
                disabled
                press_clicks=false
                on_click={move || root.click(&key.get_untracked(), 1, Modifiers::NONE)}
                on_activate={move || root.choose(&key.get_untracked(), 2)}
                on_key={move |press: KeyPress| {
                    let key = key.get_untracked();
                    // One disabled with the keyboard on it only lets it go on.
                    if disabled.get_untracked() {
                        return arrangement.key_press.call((key, press));
                    }
                    let held = press.modifiers;
                    if press.key == Key::Enter && commanded(held) && !held.shift && !held.alt {
                        if press.pressed && !press.repeat {
                            root.open(&key, 2, true);
                        }
                        return true;
                    }
                    if root.many && commanded(held) && !held.shift && !held.alt {
                        let select: Option<fn(CollectionRoot<K>, &K)> = match press.key {
                            Key::Space => Some(CollectionRoot::toggle),
                            Key::A => Some(|root, _| root.select_all()),
                            _ => None,
                        };
                        if let Some(select) = select {
                            if press.pressed && !press.repeat {
                                select(root, &key);
                            }
                            return true;
                        }
                    }
                    let edits = press.key == Key::F2
                        && !held.ctrl
                        && !held.alt
                        && !root.on_edit.is_empty();
                    if !edits {
                        let pressed = press.pressed;
                        let taken = arrangement.key_press.call((key.clone(), press));
                        if taken && pressed && held.shift && root.many {
                            root.select_as_moved(&key);
                        }
                        return taken;
                    }
                    if press.pressed {
                        root.on_edit.call(key);
                    }
                    true
                }}
                on_text={move |text: String| {
                    roving.typeahead(&key.get_untracked(), &text, |key| root.item.call(key.clone()).label);
                }}
            >|handle: CompositeEntryHandle| {
                let handle = CollectionEntryHandle {
                    key,
                    item,
                    depth,
                    selected: create_memo(move || selected.get() || flags.with(|flags| flags.highlighted)),
                    current,
                    buries_current: flag(|flags| flags.buries_current),
                    landing: flag(|flags| flags.landing),
                    focused: handle.focused,
                    hovered: hovered.read_only(),
                    active: active.read_only(),
                    editing,
                    has_menu,
                };
                view! {
                    <WithMenu menu>|| { face.call(handle) }</WithMenu>
                }
            }</CompositeEntry>
        </DraggedRow>
    }
}

/// The part of the [`CollectionEntry`] it is placed in where a press selects it, and opens it.
#[component]
pub fn CollectionEntryArea(children: Child) -> NodeId {
    let CollectionEntryRoot {
        click,
        open_beside,
        editing,
        item,
        dragged,
        hovered,
        active,
        ..
    } = CollectionEntryRoot::of("CollectionEntryArea");
    // A press that ends a rename does no more than that.
    let renaming = StoredCell::new(false);
    let press = crate::Press::new()
        .on_click_at(move |press: PointerPress| {
            if !dragged.get() && !renaming.get() {
                click.call(press);
            }
        })
        .on_middle_click(move || {
            if !editing.get_untracked() {
                open_beside.call(());
            }
        })
        .on_pressed_change(move |now: bool| {
            if now {
                renaming.set(editing.get_untracked());
            }
            active.set(now);
        });
    view! {
        <Interactive
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            leaves_controls=true
            cursor={move || item.with(|item| (!item.disabled).then_some(CursorIcon::PointingHand))}
            on_hover_change={hovered}
        >
            {children}
        </Interactive>
    }
}

const MENU_BUTTON_LABEL: &str = "More actions";

/// A button opening the menu of the [`CollectionEntry`] it is placed in, which has one.
#[component]
pub fn CollectionEntryMenuButton(#[prop(children)] face: Render<ButtonHandle, NodeId>) -> NodeId {
    assert!(
        CollectionEntryRoot::of("CollectionEntryMenuButton").has_menu,
        "a `CollectionEntryMenuButton` is placed in an entry that has a menu"
    );
    view! {
        <Button opens=Opens::Menu label=MENU_BUTTON_LABEL icon_only=true tab_stop=false face />
    }
}

/// A button opening `menu`.
#[component]
pub(super) fn MoreButton(
    menu: ItemContextMenu,
    tab_stop: bool,
    face: Render<ButtonHandle, NodeId>,
) -> NodeId {
    let ItemContextMenu { items, popup } = menu;
    let built = create_signal(false);
    view! {
        <Menu
            items={view! {
                <ItemsWhile built menu=items />
            }}
            built
        >||
            <List spacing=0.0>
                <Button opens=Opens::Menu label=MENU_BUTTON_LABEL icon_only=true tab_stop face />
                <MenuPopup face=popup />
            </List>
        </Menu>
    }
}

/// The field for the name of the [`CollectionEntry`] it is placed in, while its handle reads
/// `editing`.
///
/// It opens focused with everything selected. Enter or losing focus reports `on_rename` with the
/// trimmed name; Escape, or an empty or unchanged name, reports `on_cancel_edit`. Either way the
/// caller clears `editing`, and after Enter or Escape the keyboard returns to the entry. Keys
/// typed here don't reach the collection.
#[component]
pub fn CollectionEntryRename(
    geometry: Prop<TextAreaGeometry>,
    text: RenderFn<TextRowHandle, NodeId>,
    #[prop(children)] face: Render<TextInputHandle, NodeId>,
) -> NodeId {
    let CollectionEntryRoot {
        item,
        naming,
        finish,
        ..
    } = CollectionEntryRoot::of("CollectionEntryRename");
    let initial = item.get_untracked().label;
    let typed = Rc::new(RefCell::new(initial.clone()));
    let done = Rc::new(Cell::new(false));
    let once = move |ending: Finish| {
        if !done.replace(true) {
            finish.call(ending);
        }
    };
    let field = NodeRef::new();
    let escape = once.clone();
    on_key(
        KeyAt::Node(field),
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if escaped {
                escape(Finish::Cancel);
            }
            escaped
        },
    );
    let back = once.clone();
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            back(Finish::Cancel);
        }
    });
    let keyboard = use_document_keyboard();
    let held = Cell::new(keyboard.get_untracked());
    let (away, left) = (once.clone(), typed.clone());
    create_effect(move || {
        let now = keyboard.get();
        if held.replace(now) && !now {
            away(Finish::Leave(left.borrow().clone()));
        }
    });
    let (submit, leave, changed) = (once.clone(), once, typed.clone());
    let built = view! {
        <TextInput
            @node_ref=&field
            value={Binding::new(initial, move |text: String| *changed.borrow_mut() = text)}
            placeholder={String::new()}
            label="Name"
            focused=true
            select_on_focus=true
            geometry
            text
            face
            on_submit={move |text: String| submit(Finish::Commit(text))}
            on_focus_change={move |focused: bool| {
                match focused {
                    true => naming.call(()),
                    false => leave(Finish::Leave(typed.borrow().clone())),
                }
            }}
        />
    };
    let measured = measure(field.get());
    let placed = create_memo(move || measured.with(Option::is_some));
    create_effect(move || {
        if placed.get() {
            field.get().reveal();
        }
    });
    built
}

fn finish_edit<K>(root: CollectionRoot<K>, key: &K, item: Memo<CollectionItem>, finish: Finish)
where
    K: Clone + Eq + Hash + 'static,
{
    let (typed, refocus) = match finish {
        Finish::Commit(typed) => (Some(typed), true),
        Finish::Leave(typed) => (Some(typed), false),
        Finish::Cancel => (None, true),
    };
    let label = item.with_untracked(|item| item.label.clone());
    let renamed = typed
        .map(|typed| typed.trim().to_owned())
        .filter(|name| !name.is_empty() && *name != label);
    match renamed {
        Some(name) => root.on_rename.call((key.clone(), name)),
        None => root.on_cancel_edit.call(key.clone()),
    }
    if refocus {
        root.focus(key.clone());
    }
}
