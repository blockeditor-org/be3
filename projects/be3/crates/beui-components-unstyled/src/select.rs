use crate::ChoiceOption;
use crate::anchored::{Anchored, PopupContent, PopupHandle};
use crate::choice::{keyed, option_key};
use crate::combo_box_trigger::{ComboBoxTrigger, ComboBoxTriggerHandle};
use crate::form::Posted;
use crate::search_list::{SearchList, SearchListApi, SearchRowHandle};
use crate::text_input::TextInputHandle;
use crate::{TextAreaGeometry, TextRow};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Key, Placement, Pos2, Rect};

pub struct SelectTriggerHandle {
    pub label: Memo<Option<String>>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

pub struct SelectOptionHandle<T> {
    pub value: T,
    pub label: Prop<String>,
    pub highlighted: Memo<bool>,
    pub hovered: ReadSignal<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Focus {
    Away,
    Search,
}

struct State<T: 'static> {
    trigger: NodeRef,
    options: Stored<Run<ChoiceOption<T>>>,
    lists: [ComponentRef<SearchListApi<u64>>; 2],
    sheet: Signal<bool>,
    open: Binding<bool>,
    /// Whether `open` has reset the search and highlight for this opening.
    prepared: Signal<bool>,
    focus: Signal<Focus>,
    query: Signal<String>,
    selected: Binding<Option<T>>,
    chosen: Memo<Option<u64>>,
    highlighted: Signal<Option<u64>>,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for State<T> {}

/// A trigger that opens a popup with a search box over the options.
///
/// Opening it focuses the search box; typing filters the options to those whose
/// label contains every typed word, ignoring case. Up/Down/Home/End on the
/// closed trigger open it with the highlight moved that way. In the popup,
/// Up/Down move the highlight without moving the search box's caret, Page
/// Up/Down a page of the list, and Home/End reach the first and last shown
/// option; Enter picks the highlighted one and closes. Escape or a press outside
/// closes without changing the selection and returns the focus to the trigger.
///
/// `selected` holds the chosen option's value; a value no option holds shows
/// nothing chosen.
#[component]
pub fn Select<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SelectApi<T>>,
    options: Children<ChoiceOption<T>>,
    selected: Binding<Option<T>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = String::new())] name: Prop<String>,
    search_placeholder: Prop<String>,
    search_content: RenderFn<TextInputHandle, NodeId>,
    search_geometry: Prop<TextAreaGeometry>,
    search_text: RenderFn<TextRow, NodeId>,
    scroll: RenderFn<NodeId, NodeId>,
    list_height: Prop<f32>,
    spacing: f32,
    trigger: Render<SelectTriggerHandle, NodeId>,
    option: RenderFn<SelectOptionHandle<T>, NodeId>,
    popup: RenderFn<PopupContent, NodeId>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
) -> NodeId
where
    T: Clone + PartialEq + 'static,
{
    let options = options.into_run();
    let among = options.clone();
    let chosen = create_memo(move || {
        selected.with(|selected| {
            let selected = selected.as_ref()?;
            among
                .items()
                .iter()
                .find(|option| option.value() == selected)
                .map(|option| option_key(option))
        })
    });
    let initial = chosen.get_untracked();

    let search_placeholder = create_memo(move || search_placeholder.get());
    let focus = create_signal(Focus::Away);
    let focused = create_selector(move || focus.get());
    let disabled = create_memo(move || disabled.get());

    let state = State {
        trigger: NodeRef::new(),
        options: store(options.clone()),
        lists: [ComponentRef::new(), ComponentRef::new()],
        sheet: create_signal(false),
        open,
        prepared: create_signal(false),
        focus,
        query: create_signal(String::new()),
        selected,
        chosen,
        highlighted: create_signal(initial),
    };
    api.fill(SelectApi(state));
    let mut was_open = false;
    create_effect(move || {
        let now = open.get();
        untrack(|| match (was_open, now) {
            (false, true) if !state.prepared.get_untracked() => prepare(state),
            (true, false) => {
                state.prepared.set(false);
                state.focus.set(Focus::Away);
            }
            _ => {}
        });
        was_open = now;
    });

    let labelled = options.clone();
    let title = label;
    let label = create_memo(move || Some(keyed(&labelled, chosen.get()?)?.label().get()));
    let trigger_content = move |handle: ComboBoxTriggerHandle| {
        trigger.call(SelectTriggerHandle {
            label,
            hovered: handle.hovered,
            active: handle.active,
            focused: handle.focused,
            disabled,
        })
    };

    let rank = move |query: String| {
        let options = state.options.value().items();
        be_lib_rank::rank(&options, &query, |option, query| {
            be_lib_rank::fuzzy_score(&option.label().get(), &[], "", query)
        })
        .into_iter()
        .map(|index| option_key(&options[index]))
        .collect()
    };
    let row_label = move |key: u64| {
        keyed(&state.options.value(), key)
            .map(|option| option.label().get())
            .unwrap_or_default()
    };
    let row_selected = move |key: u64| state.chosen.get() == Some(key);
    let row = move |handle: SearchRowHandle<u64>| {
        let Some(shown) = untrack(|| keyed(&state.options.value(), handle.key)) else {
            return view! {
                <Frame />
            };
        };
        let built = option.call(SelectOptionHandle {
            value: shown.value().clone(),
            label: shown.label().into_prop(),
            highlighted: handle.highlighted,
            hovered: handle.hovered,
        });
        if let Some(test_id) = shown.test_id() {
            bind_test_id(built, test_id);
        }
        built
    };

    let valued = options.clone();
    let posted = create_memo(move || Some(keyed(&valued, chosen.get()?)?.posted().get()));
    let select = view! {
        <List spacing=0.0>
            <ComboBoxTrigger
                @node_ref={&state.trigger}
                label={title}
                value={label}
                expanded={move || state.open.get()}
                disabled={disabled}
                content={trigger_content}
                on_click={move || toggle(state)}
                on_step={move |key: Key| step(state, key)}
            />
            <Anchored
                anchor={state.trigger}
                at
                placement
                bounds
                trigger={Some(state.trigger)}
                open
            >|handle: PopupHandle| {
                let PopupHandle { sheet, shown, .. } = handle;
                create_effect(move || {
                    if shown.get() {
                        state.sheet.set(sheet);
                    }
                });
                let content = BuildFn::new(move || view! {
                    <SearchList
                        api={state.lists[usize::from(sheet)]}
                        query={state.query}
                        highlighted={state.highlighted}
                        rank
                        highlight_first=false
                        on_choose={move |key: u64| confirm(state, key)}
                        focused={create_memo(move || shown.get() && focused.is_selected(&Focus::Search))}
                        keyboard_on_focus=false
                        on_focus_change={move |has_focus: bool| blur(state, has_focus)}
                        placeholder={search_placeholder}
                        geometry={search_geometry}
                        text={search_text}
                        field={search_content}
                        list_height
                        spacing
                        scroll
                        row_label
                        row_selected={Some(Func::new(row_selected))}
                        row
                    />
                });
                popup.call(PopupContent {
                    popup: handle,
                    content,
                })
            }</Anchored>
        </List>
    };
    view! {
        <Posted name value={posted} disabled content={select} />
    }
}

fn blur<T>(state: State<T>, has_focus: bool) {
    if !has_focus && state.focus.get_untracked() == Focus::Search {
        state.focus.set(Focus::Away);
    }
}

/// Opens the list from the closed trigger with the highlight moved by `key`.
fn step<T: Clone + PartialEq + 'static>(state: State<T>, key: Key) {
    open(state);
    let options = state.options.value().get_untracked();
    let count = options.len();
    let current = state
        .highlighted
        .get_untracked()
        .and_then(|key| options.iter().position(|option| option_key(option) == key));
    let next = match key {
        Key::ArrowDown => current.map_or(0, |at| (at + 1).min(count.saturating_sub(1))),
        Key::ArrowUp => current.map_or(0, |at| at.saturating_sub(1)),
        Key::Home => 0,
        _ => count.saturating_sub(1),
    };
    state
        .highlighted
        .set(options.get(next).map(|option| option_key(option)));
}

fn toggle<T: Clone + PartialEq + 'static>(state: State<T>) {
    match state.open.get_untracked() {
        true => dismiss(state),
        false => open(state),
    }
}

fn open<T: Clone + PartialEq + 'static>(state: State<T>) {
    prepare(state);
    state.open.set(true);
}

/// Clears the search, highlights the chosen option and focuses the search box, once for
/// each opening, however it opened.
fn prepare<T: Clone + PartialEq + 'static>(state: State<T>) {
    state.prepared.set(true);
    state.query.set(String::new());
    state.highlighted.set(state.chosen.get_untracked());
    state.focus.set(Focus::Search);
}

fn dismiss<T>(state: State<T>) {
    state.open.set(false);
}

/// Chooses the option the row was built for, wherever it now sits among the options.
fn confirm<T: Clone + PartialEq + 'static>(state: State<T>, key: u64) {
    if let Some(option) = untrack(|| keyed(&state.options.value(), key)) {
        let value = option.value().clone();
        state.selected.update(|selected| *selected = Some(value));
    }
    dismiss(state);
}

pub struct SelectApi<T: 'static>(State<T>);

impl<T> Clone for SelectApi<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for SelectApi<T> {}

impl<T: Clone + PartialEq + 'static> SelectApi<T> {
    fn list(&self) -> ComponentRef<SearchListApi<u64>> {
        self.0.lists[usize::from(self.0.sheet.get_untracked())]
    }

    /// The chosen option's value, or `None` while no option holds the bound value.
    pub fn selected(&self) -> Option<T> {
        let state = self.0;
        let key = state.chosen.get_untracked()?;
        untrack(|| keyed(&state.options.value(), key)).map(|option| option.value().clone())
    }

    pub fn open(&self) -> bool {
        self.0.open.get()
    }

    pub fn trigger(&self) -> NodeId {
        self.0.trigger.get()
    }

    pub fn search(&self) -> NodeId {
        self.list().get().search()
    }

    /// The row the open popup shows for the option holding `value`.
    pub fn option_button(&self, value: &T) -> Option<NodeId> {
        let key = self
            .0
            .options
            .value()
            .get_untracked()
            .iter()
            .find(|option| option.value() == value)
            .map(|option| option_key(option))?;
        self.list().try_get()?.row(&key)
    }

    /// The value of the option the popup highlights.
    pub fn highlighted(&self) -> Option<T> {
        let key = self.0.highlighted.get_untracked()?;
        untrack(|| keyed(&self.0.options.value(), key)).map(|option| option.value().clone())
    }
}
