use crate::context_menu::TextMenuParts;
use crate::theme::use_theme;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::MenuItem;
use beui_components_unstyled::actions::Chord;
use beui_components_unstyled::{
    COPY_KEY, LookUp, SELECT_ALL_KEY, Selectable, SelectableState, SelectionMark, copy_selection,
};
use beui_view::nodes::TreeNode;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Rect;

/// Makes the plain text nodes under it selectable together: a drag selects from
/// one text to another in tree order (and scrolls the scroll around it past its
/// edge), a double click selects a word and a triple click a whole text,
/// Shift+click extends, and a click clears. `copy_key` (Ctrl+C) copies the
/// selection, joining texts on one line with a space and lines with a line
/// break; `select_all_key` (Ctrl+A) selects everything under it. `None` turns
/// either off, as the terminal does to leave them to the shell; the secondary
/// click menu shows whichever keys are set, and looks a word up (`provide_dictionary`). It is not a Tab stop: the keys also
/// reach it from a focused control inside it.
#[component]
pub fn SelectableText(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SelectableState>,
    children: NodeId,
    #[prop(default = 0.0)] child_grow: Prop<f32>,
    #[prop(default = Some(COPY_KEY))] copy_key: Prop<Option<Chord>>,
    #[prop(default = Some(SELECT_ALL_KEY))] select_all_key: Prop<Option<Chord>>,
) -> NodeId {
    let theme = use_theme();
    let state = SelectableState::default();
    api.fill(state);
    let on_mark = move |mark: SelectionMark| {
        untrack(|| match mark {
            SelectionMark::Text { text, range } => {
                text.set_text_selection(range.map(|range| (range, theme.selection.get())));
            }
            SelectionMark::Handles { text, handles } => {
                let color = theme.accent.get();
                let handles = handles.into_iter().map(|(at, handle)| (at, handle, color));
                text.set_text_selection_handles(handles.collect());
            }
        });
    };
    create_effect(move || {
        theme.selection.track();
        theme.accent.track();
        untrack(|| state.mark());
    });
    let toolbar_at = create_signal(None::<Rect>);
    let copy_label = create_memo(move || copy_key.get().map(Chord::label).unwrap_or_default());
    let select_all_label =
        create_memo(move || select_all_key.get().map(Chord::label).unwrap_or_default());
    let look_up = LookUp::provide();
    let built = create_signal(false);
    let word = create_memo(move || {
        // As the menu or its toolbar opens: what is selected stays as it is under them.
        built.track();
        toolbar_at.track();
        let selected = untrack(|| match look_up.available() {
            true => state.selected_text(),
            false => String::new(),
        });
        Some(selected).filter(|selected| look_up.offers(selected))
    });
    view! {
        <unstyled::ContextMenu
            built
            toolbar_at
            items={view! {
                <MenuItem
                    label="Copy"
                    shortcut={copy_label}
                    on_click={move || copy_selection(state)}
                />
                <Show value={word}>|word: ReadSignal<String>|
                    <MenuItem
                        label="Look Up"
                        on_click={move || {
                            look_up.ask(&word.get_untracked(), state.selection_rect());
                        }}
                    />
                </Show>
                <MenuItem
                    label="Select All"
                    shortcut={select_all_label}
                    on_click={move || state.select_all()}
                />
            }}
        >||
            <TextMenuParts grow={child_grow}>
                <Selectable state on_mark copy_key select_all_key on_toolbar={toolbar_at}>
                    {children}
                </Selectable>
            </TextMenuParts>
        </unstyled::ContextMenu>
    }
}
