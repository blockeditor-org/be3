use beui_text_editor_core::{CopyMode, EditorCommand};

use crate::ContextMenu;
use crate::MenuItem;
use crate::{Cursors, TextAreaState};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Rect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum MenuAction {
    Copy,
    Cut,
    Paste,
    SelectAll,
}

impl MenuAction {
    fn label(self) -> &'static str {
        match self {
            MenuAction::Copy => "Copy",
            MenuAction::Cut => "Cut",
            MenuAction::Paste => "Paste",
            MenuAction::SelectAll => "Select All",
        }
    }
}

/// The context menu of the text `state` holds: a `ContextMenu` whose items copy, cut, paste and
/// select all. What it builds is given what asks for the menu's toolbar over a selection, or
/// with `None` takes it back; place the menu's popup with `SheetWhen::Never`, as a sheet would
/// cover the text.
#[component]
pub fn TextContextMenu(
    state: TextAreaState,
    #[prop(default = false)] masked: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] read_only: Prop<bool>,
    #[prop(children)] content: Render<Callback<Option<Rect>>, NodeId>,
) -> NodeId {
    // A request is for the cursors it was made at, and lapses once they move.
    let requested = create_signal(None::<(Rect, Cursors)>);
    let cursors = state.cursors();
    let toolbar_at = create_memo(move || {
        requested
            .get()
            .filter(|(_, made_at)| cursors.with(|now| now == made_at))
            .map(|(rect, _)| rect)
    });
    let actions = create_memo(move || {
        cursors.track();
        let selected = state
            .selection_ranges()
            .iter()
            .any(|range| !range.is_empty());
        let copies = selected && !masked.get();
        let edits = !read_only.get();
        [
            (MenuAction::Copy, copies),
            (MenuAction::Cut, copies && edits),
            (MenuAction::Paste, edits),
            (MenuAction::SelectAll, true),
        ]
        .into_iter()
        .filter_map(|(action, shown)| shown.then_some(action))
        .collect::<Vec<_>>()
    });
    let off = create_memo(move || disabled.get());
    let open = Callback::new(move |at: Option<Rect>| {
        let at = at.filter(|_| !off.get_untracked());
        requested.set(at.map(|rect| (rect, cursors.get_untracked())));
    });
    view! {
        <ContextMenu
            disabled={off}
            toolbar_at
            opens_on_hold=false
            on_toolbar_close={move || requested.set(None)}
            items={view! {
                <ForEach value={actions}>|action: MenuAction|
                    <MenuItem
                        label={action.label().to_owned()}
                        on_click={move || {
                            state.focus();
                            run(&state, action);
                        }}
                    />
                </ForEach>
            }}
        >|| {
            content.call(open)
        }</ContextMenu>
    }
}

fn run(state: &TextAreaState, action: MenuAction) {
    match action {
        MenuAction::Copy | MenuAction::Cut => {
            let mode = match action {
                MenuAction::Cut => CopyMode::Cut,
                _ => CopyMode::Copy,
            };
            state.copy_to_clipboard(mode);
        }
        MenuAction::Paste => request_paste(),
        MenuAction::SelectAll => state.execute(EditorCommand::SelectAll),
    }
}
