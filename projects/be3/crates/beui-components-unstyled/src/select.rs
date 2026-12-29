use std::rc::Rc;

use be_lib_stable_hash::HashMap;

use crate::ChoiceItem;
use crate::anchored::{Anchored, PopupHandle};
use crate::choice::option_key;
use crate::combo_box_trigger::{ComboBoxTrigger, ComboBoxTriggerHandle};
use crate::form::Posted;
use crate::search_list::{SearchList, SearchListApi, SearchListRow, SearchListRowHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Key;

pub struct SelectTriggerHandle {
    /// What is chosen with it.
    pub title: Memo<String>,
    pub label: Memo<Option<String>>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

pub struct SelectOptionHandle {
    pub label: Memo<String>,
    pub highlighted: Memo<bool>,
    pub hovered: ReadSignal<bool>,
}

/// A select's options by their keys. An option keeps its key for as long as it lives, so the same
/// keys are the same options.
struct Keyed<T>(HashMap<u64, Rc<ChoiceItem<T>>>);

impl<T> PartialEq for Keyed<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.keys().all(|key| other.0.contains_key(key))
    }
}

/// What the parts of one `Select` share, found through context. Options go by their keys.
#[derive(Clone, Copy)]
struct SelectRoot {
    trigger: NodeRef,
    /// The options' keys, in order.
    keys: Memo<Vec<u64>>,
    label_of: Func<u64, String>,
    test_id_of: Func<u64, Option<Prop<String>>>,
    select: Callback<u64>,
    chosen: Memo<Option<u64>>,
    title: Memo<String>,
    disabled: Memo<bool>,
    lists: [ComponentRef<SearchListApi<u64>>; 2],
    sheet: Signal<bool>,
    open: Signal<bool>,
    searching: Signal<bool>,
    query: Signal<String>,
    highlighted: Signal<Option<u64>>,
}

impl SelectRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Select`"))
    }

    /// Opens the list with nothing searched and the chosen option highlighted, and focuses the
    /// search field.
    fn open(self) {
        self.query.set(String::new());
        self.highlighted.set(self.chosen.get_untracked());
        self.searching.set(true);
        self.open.set(true);
    }

    fn close(self) {
        self.open.set(false);
        self.searching.set(false);
    }

    /// Opens the list from the closed trigger with the highlight moved by `key`.
    fn step(self, key: Key) {
        self.open();
        let keys = self.keys.get_untracked();
        let last = keys.len().saturating_sub(1);
        let current = self
            .highlighted
            .get_untracked()
            .and_then(|key| keys.iter().position(|option| *option == key));
        let next = match key {
            Key::ArrowDown => current.map_or(0, |at| (at + 1).min(last)),
            Key::ArrowUp => current.map_or(0, |at| at.saturating_sub(1)),
            Key::Home => 0,
            _ => last,
        };
        self.highlighted.set(keys.get(next).copied());
    }
}

/// The root of a select, which lays out nothing itself: among what it builds are a
/// [`SelectTrigger`] and, after it, a [`SelectPopup`] whose face holds the options, searched
/// through ([`SelectList`]).
///
/// Opening it focuses the search field; typing narrows the options to those it matches. Up, Down,
/// Home and End on the closed trigger open it with the highlight moved that way. In the popup,
/// Up/Down move the highlight without moving the search field's caret, Page
/// Up/Down a page of the list, and Home/End reach the first and last shown
/// option; Enter picks the highlighted one and closes. Escape or a press outside
/// closes without changing the selection and returns the focus to the trigger.
///
/// `selected` holds the chosen option's value; a value no option holds shows
/// nothing chosen.
#[component]
pub fn Select<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SelectApi<T>>,
    options: Children<ChoiceItem<T>>,
    selected: Binding<Option<T>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = String::new())] name: Prop<String>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    T: Clone + PartialEq + 'static,
{
    let options = store(options.into_run());
    let by_key = create_memo(move || {
        let options = options.value().items();
        Keyed(
            options
                .into_iter()
                .map(|option| (option_key(&option), option))
                .collect(),
        )
    });
    let keyed = move |key: u64| by_key.with(|options| options.0.get(&key).cloned());
    let chosen = create_memo(move || {
        selected.with(|selected| {
            let selected = selected.as_ref()?;
            options
                .value()
                .items()
                .iter()
                .find(|option| option.value() == selected)
                .map(|option| option_key(option))
        })
    });
    let disabled = disabled.memo();
    let root = SelectRoot {
        trigger: NodeRef::new(),
        keys: create_memo(move || {
            let options = options.value().items();
            options.iter().map(|option| option_key(option)).collect()
        }),
        label_of: Func::new(move |key: u64| {
            keyed(key)
                .map(|option| option.label().get())
                .unwrap_or_default()
        }),
        test_id_of: Func::new(move |key: u64| keyed(key)?.test_id()),
        select: Callback::new(move |key: u64| {
            if let Some(option) = untrack(|| keyed(key)) {
                let value = option.value().clone();
                selected.update(|selected| *selected = Some(value));
            }
        }),
        chosen,
        title: label.memo(),
        disabled,
        lists: [ComponentRef::new(), ComponentRef::new()],
        sheet: create_signal(false),
        open: create_signal(false),
        searching: create_signal(false),
        query: create_signal(String::new()),
        highlighted: create_signal(chosen.get_untracked()),
    };
    api.fill(SelectApi { root, by_key });
    provide_context(root);
    let posted = create_memo(move || Some(keyed(chosen.get()?)?.posted().get()));
    let content = content.call();
    view! {
        <Posted name value={posted} disabled content />
    }
}

/// The control of the [`Select`] it is placed in: a press opens and closes its popup.
#[component]
pub fn SelectTrigger(#[prop(children)] face: Render<SelectTriggerHandle, NodeId>) -> NodeId {
    let root = SelectRoot::of("SelectTrigger");
    let label = create_memo(move || Some(root.label_of.call(root.chosen.get()?)));
    view! {
        <ComboBoxTrigger
            @node_ref={&root.trigger}
            label={root.title}
            value={label}
            expanded={root.open}
            disabled={root.disabled}
            on_click={move || match root.open.get_untracked() {
                true => root.close(),
                false => root.open(),
            }}
            on_step={move |key: Key| root.step(key)}
        >|handle: ComboBoxTriggerHandle| {
            face.call(SelectTriggerHandle {
                title: root.title,
                label,
                hovered: handle.hovered,
                active: handle.active,
                focused: handle.focused,
                disabled: root.disabled,
            })
        }</ComboBoxTrigger>
    }
}

/// What the [`Select`] it is placed in opens beneath its trigger, or the sheet its face builds:
/// the face places [`SelectList`].
#[component]
pub fn SelectPopup(
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let root = SelectRoot::of("SelectPopup");
    let open = Binding::new(root.open, move |open: bool| match open {
        true => root.open(),
        false => root.close(),
    });
    view! {
        <Anchored anchor={root.trigger} trigger={Some(root.trigger)} open face />
    }
}

/// The options of the [`Select`] it is placed in, in its `popup`: a `SearchList` whose face,
/// given the keys of the options that match, places a `SearchListField` and a [`SelectOption`] for
/// each key.
#[component]
pub fn SelectList(
    popup: PopupHandle,
    #[prop(children)] face: Render<Memo<Vec<u64>>, NodeId>,
) -> NodeId {
    let root = SelectRoot::of("SelectList");
    let PopupHandle { sheet, open, .. } = popup;
    create_effect(move || {
        if open.get() {
            root.sheet.set(sheet);
        }
    });
    let rank = move |query: String| {
        let keys = root.keys.get();
        be_lib_rank::rank(&keys, &query, |key, query| {
            be_lib_rank::fuzzy_score(&root.label_of.call(*key), &[], "", query)
        })
        .into_iter()
        .map(|at| keys[at])
        .collect()
    };
    view! {
        <SearchList
            api={root.lists[usize::from(sheet)]}
            query={root.query}
            highlighted={root.highlighted}
            rank
            highlight_first=false
            on_select={move |key: u64| {
                root.select.call(key);
                root.close();
            }}
            focused={move || open.get() && root.searching.get()}
            on_focus_change={move |has_focus: bool| {
                if !has_focus {
                    root.searching.set(false);
                }
            }}
            face
        />
    }
}

/// The option `key` names in the [`SelectList`] it is placed in: a press chooses it, wherever
/// it now sits among the options, and closes the popup.
#[component]
pub fn SelectOption(
    key: u64,
    #[prop(children)] face: Render<SelectOptionHandle, NodeId>,
) -> NodeId {
    let root = SelectRoot::of("SelectOption");
    let label = create_memo(move || root.label_of.call(key));
    let option = view! {
        <SearchListRow
            key
            label
            selected={move || root.chosen.get() == Some(key)}
        >|row: SearchListRowHandle| {
            face.call(SelectOptionHandle {
                label,
                highlighted: row.highlighted,
                hovered: row.hovered,
            })
        }</SearchListRow>
    };
    if let Some(test_id) = untrack(|| root.test_id_of.call(key)) {
        bind_test_id(option, test_id);
    }
    option
}

pub struct SelectApi<T: 'static> {
    root: SelectRoot,
    by_key: Memo<Keyed<T>>,
}

impl<T> Clone for SelectApi<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for SelectApi<T> {}

impl<T: Clone + PartialEq + 'static> SelectApi<T> {
    fn list(&self) -> ComponentRef<SearchListApi<u64>> {
        self.root.lists[usize::from(self.root.sheet.get_untracked())]
    }

    fn value_of(&self, key: Option<u64>) -> Option<T> {
        let key = key?;
        self.by_key
            .with_untracked(|options| Some(options.0.get(&key)?.value().clone()))
    }

    /// The chosen option's value, or `None` while no option holds the bound value.
    pub fn selected(&self) -> Option<T> {
        self.value_of(self.root.chosen.get_untracked())
    }

    pub fn open(&self) -> bool {
        self.root.open.get()
    }

    pub fn trigger(&self) -> NodeId {
        self.root.trigger.get()
    }

    pub fn search(&self) -> NodeId {
        self.list().get().search()
    }

    /// The row the open popup shows for the option holding `value`.
    pub fn option_button(&self, value: &T) -> Option<NodeId> {
        let key = self.by_key.with_untracked(|options| {
            let mut options = options.0.iter();
            options
                .find(|(_, option)| option.value() == value)
                .map(|(key, _)| *key)
        })?;
        self.list().try_get()?.row(&key)
    }

    /// The value of the option the popup highlights.
    pub fn highlighted(&self) -> Option<T> {
        self.value_of(self.root.highlighted.get_untracked())
    }
}
