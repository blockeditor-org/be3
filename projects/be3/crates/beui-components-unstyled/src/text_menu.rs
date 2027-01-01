use std::time::Duration;

use beui_text_editor_core::{CopyMode, EditorCommand};

use crate::ContextMenu;
use crate::LookUp;
use crate::MenuItem;
use crate::MenuNote;
use crate::TextAreaState;
use crate::TextWidget;
use crate::text_area::selected_block;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum MenuAction {
    Open,
    Copy,
    Cut,
    Paste,
    LookUp,
    SelectAll,
}

impl MenuAction {
    fn label(self) -> &'static str {
        match self {
            MenuAction::Open => "Open",
            MenuAction::Copy => "Copy",
            MenuAction::Cut => "Cut",
            MenuAction::Paste => "Paste",
            MenuAction::LookUp => "Look Up",
            MenuAction::SelectAll => "Select All",
        }
    }
}

/// The context menu of the text `state` holds: a `ContextMenu` whose items open the one of its
/// `widgets` that stands in place of the selected line, for `on_widget_open` to do, copy, cut, paste,
/// look the selection up (`provide_dictionary`) and select all, after a line that names it, and
/// whose toolbar is where the text asks for one; place the menu's popup with `SheetWhen::Never`, as
/// a sheet would cover the text, and among what it builds a face of the [`LookUp`] it provides.
#[component]
pub fn TextContextMenu(
    state: TextAreaState,
    #[prop(default = false)] masked: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] read_only: Prop<bool>,
    #[prop(default = Vec::new())] widgets: Prop<Vec<TextWidget>>,
    on_widget_open: Callback<usize>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let look_up = LookUp::provide();
    let off = disabled.memo();
    let cursors = state.cursors();
    let toolbar_at = create_memo(move || state.toolbar().filter(|_| !off.get()));
    let content_changed = state.content();
    let widgets = widgets.memo();
    let block = create_memo(move || {
        cursors.track();
        content_changed.track();
        widgets.with(|widgets| selected_block(state, widgets))
    });
    let opens = create_memo(move || {
        let opens = |block: &usize| widgets.with(|widgets| !widgets[*block].broken);
        (block.get())
            .filter(|_| !on_widget_open.is_empty())
            .filter(opens)
    });
    // What it is called, and what else there is to say of it.
    let called = create_memo(move || {
        let block = block.get()?;
        let said = widgets.with(|widgets| {
            let widget = &widgets[block];
            [&widget.label, &widget.note].map(String::clone)
        });
        said.iter().any(|said| !said.is_empty()).then_some(said)
    });
    let actions = create_memo(move || {
        cursors.track();
        content_changed.track();
        let ranges = state.selection_ranges();
        let selected = ranges.iter().any(|range| !range.is_empty());
        let all = 0..state.with_snapshot(|snapshot| snapshot.bytes.len());
        let copies = selected && !masked.get();
        let edits = !read_only.get();
        let looks_up = copies && selected_text(&state).is_some_and(|text| look_up.offers(&text));
        [
            (MenuAction::Open, opens.get().is_some()),
            (MenuAction::Copy, copies),
            (MenuAction::Cut, copies && edits),
            (MenuAction::Paste, edits),
            (MenuAction::LookUp, looks_up),
            // A block's own are as many as a phone has room for.
            (
                MenuAction::SelectAll,
                opens.get().is_none() && !ranges.contains(&all),
            ),
        ]
        .into_iter()
        .filter_map(|(action, shown)| shown.then_some(action))
        .collect::<Vec<_>>()
    });
    let nothing = create_memo(move || off.get() || actions.with(Vec::is_empty));
    view! {
        <ContextMenu
            disabled={nothing}
            toolbar_at={Binding::new(toolbar_at, move |_| state.hide_toolbar())}
            items={view! {
                <Show value={called}>|called: ReadSignal<[String; 2]>|
                    <MenuNote
                        label={move || called.with(|[name, _]| name.clone())}
                        detail={move || called.with(|[_, note]| note.clone())}
                    />
                </Show>
                <ForEach value={actions}>|action: MenuAction|
                    <MenuItem
                        label={action.label().to_owned()}
                        on_click={move || {
                            state.focus();
                            run(&state, look_up, action, || {
                                if let Some(block) = opens.get_untracked() {
                                    on_widget_open.call(block);
                                }
                            });
                        }}
                    />
                </ForEach>
            }}
        >|| {
            content.call()
        }</ContextMenu>
    }
}

/// What of one place alone is selected.
fn selected_text(state: &TextAreaState) -> Option<String> {
    let ranges = state.selection_ranges();
    let mut selected = ranges.into_iter().filter(|range| !range.is_empty());
    let (range, None) = (selected.next()?, selected.next()) else {
        return None;
    };
    state.with_snapshot(|snapshot| {
        let bytes = snapshot.bytes.get(range)?;
        // No more than a word may have, however much is selected.
        (bytes.len() <= LookUp::LONGEST).then(|| String::from_utf8_lossy(bytes).into_owned())
    })
}

fn run(state: &TextAreaState, look_up: LookUp, action: MenuAction, open: impl FnOnce()) {
    match action {
        MenuAction::Open => open(),
        MenuAction::Copy | MenuAction::Cut => {
            let mode = match action {
                MenuAction::Cut => CopyMode::Cut,
                _ => CopyMode::Copy,
            };
            state.copy_to_clipboard(mode);
        }
        MenuAction::Paste => request_paste(),
        MenuAction::LookUp => {
            if let Some(selected) = selected_text(state) {
                look_up.ask(&selected, state.layout().get_untracked().selection_rect());
            }
        }
        MenuAction::SelectAll => {
            state.execute(EditorCommand::SelectAll);
            if state.touch_mode().get_untracked() {
                state.layout().get_untracked().show_toolbar();
            }
        }
    }
}

/// Whether something was copied so lately that a tap where it may go offers to paste it, as on
/// Android.
pub(crate) fn copied_lately() -> bool {
    const LATELY: Duration = Duration::from_secs(15);
    copied_at().is_some_and(|at| now().saturating_duration_since(at) < LATELY)
}
