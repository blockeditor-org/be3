use std::cell::Cell;
use std::time::{Duration, Instant};

use beui_text_editor_core::{CopyMode, EditorCommand};

use crate::ContextMenu;
use crate::MenuItem;
use crate::TextAreaState;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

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
/// select all, and whose toolbar is where the text asks for one; place the menu's popup with
/// `SheetWhen::Never`, as a sheet would cover the text.
#[component]
pub fn TextContextMenu(
    state: TextAreaState,
    #[prop(default = false)] masked: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] read_only: Prop<bool>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let off = disabled.memo();
    let cursors = state.cursors();
    let toolbar_at = create_memo(move || state.toolbar().filter(|_| !off.get()));
    let content_changed = state.content();
    let actions = create_memo(move || {
        cursors.track();
        content_changed.track();
        let ranges = state.selection_ranges();
        let selected = ranges.iter().any(|range| !range.is_empty());
        let all = 0..state.with_snapshot(|snapshot| snapshot.bytes.len());
        let copies = selected && !masked.get();
        let edits = !read_only.get();
        [
            (MenuAction::Copy, copies),
            (MenuAction::Cut, copies && edits),
            (MenuAction::Paste, edits),
            (MenuAction::SelectAll, !ranges.contains(&all)),
        ]
        .into_iter()
        .filter_map(|(action, shown)| shown.then_some(action))
        .collect::<Vec<_>>()
    });
    let off = create_memo(move || off.get() || actions.with(Vec::is_empty));
    view! {
        <ContextMenu
            disabled={off}
            toolbar_at={Binding::new(toolbar_at, move |at| state.set_toolbar(at))}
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
            content.call()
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
        MenuAction::SelectAll => {
            state.execute(EditorCommand::SelectAll);
            if state.touch_mode().get_untracked() {
                state.layout().get_untracked().show_toolbar();
            }
        }
    }
}

thread_local! {
    static COPIED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Notes that a text was copied or cut.
pub(crate) fn copied() {
    COPIED.set(Some(now()));
}

/// Whether a text was copied so lately that a tap where it may go offers to paste it, as on
/// Android.
pub(crate) fn copied_lately() -> bool {
    const LATELY: Duration = Duration::from_secs(15);
    COPIED
        .get()
        .is_some_and(|at| now().saturating_duration_since(at) < LATELY)
}
