//! The rows a shell picks a window or display from, on a host that shows only what is picked
//! (`Desktop::picks_windows`, Windows). Mounting them is what makes the host list
//! (`Desktop::on_pickable_windows`), so mount them only while shown.

use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{ICON_APP_WINDOW, ICON_MONITOR};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{Editor, PickableWindow, WindowKind, keep};

const SECTION_SPACING: Space = Space::Md;

/// Whether the host shows only what the person picks.
pub fn picks_windows(editor: Editor) -> Memo<bool> {
    create_memo(move || {
        Desktop::of(editor)
            .picks_windows()
            .get()
            .unwrap_or_default()
    })
}

/// What can be picked, in sections: displays then windows; or, for a tab kept for `program_id`,
/// that program's windows then the rest. A row picks its entry, answering `launch`, then
/// `on_picked` runs. Test ids are `{prefix}.{id}`, and `{prefix}.none` when nothing is listed.
#[component]
pub fn PickableList(
    editor: Editor,
    prefix: String,
    #[prop(default = None)] program_id: Option<String>,
    #[prop(default = None)] launch: Option<u64>,
    on_picked: Callback<()>,
) -> NodeId {
    let pickable = create_signal(Vec::new());
    keep(Desktop::of(editor).on_pickable_windows(move |listed| pickable.set(listed)));
    let sorted = move |keep: Box<dyn Fn(&PickableWindow) -> bool>| {
        create_memo(move || {
            pickable.with(|listed| {
                listed
                    .iter()
                    .filter(|listed| keep(listed))
                    .map(|listed| listed.id)
                    .collect::<Vec<u64>>()
            })
        })
    };
    let ((first, first_ids), (second, second_ids)) = match program_id.clone() {
        None => (
            (
                "Displays",
                sorted(Box::new(|listed| listed.kind == WindowKind::Display)),
            ),
            (
                "Windows",
                sorted(Box::new(|listed| listed.kind == WindowKind::Window)),
            ),
        ),
        Some(program) => {
            let other = program.clone();
            (
                (
                    "Its program's windows",
                    sorted(Box::new(move |listed| {
                        listed.kind == WindowKind::Window && listed.program_id == program
                    })),
                ),
                (
                    "Other windows",
                    sorted(Box::new(move |listed| {
                        listed.kind == WindowKind::Window && listed.program_id != other
                    })),
                ),
            )
        }
    };
    let none = create_memo(move || first_ids.with(Vec::is_empty) && second_ids.with(Vec::is_empty));
    let held = prefix.clone();
    let row_prefix = create_memo(move || held.clone());
    let row = move |id: u64| {
        let listed = create_memo(move || {
            pickable.with(|listed| listed.iter().find(|listed| listed.id == id).cloned())
        });
        let glyph = create_memo(move || {
            match listed.with(|listed| listed.as_ref().map(|listed| listed.kind)) {
                Some(WindowKind::Display) => ICON_MONITOR,
                _ => ICON_APP_WINDOW,
            }
        });
        let label = create_memo(move || {
            listed.with(
                |listed| match listed.as_ref().map(|listed| listed.title.trim()) {
                    Some(title) if !title.is_empty() => title.to_owned(),
                    _ => "Untitled window".to_owned(),
                },
            )
        });
        view! {
            <ActionRow
                label
                glyph
                @test_id={format!("{}.{id}", row_prefix.get_untracked())}
                on_click={move || {
                    Desktop::of(editor).pick(id, launch);
                    on_picked.call(());
                }}
            />
        }
    };
    let section = move |heading: &'static str, listed: Memo<Vec<u64>>| {
        view! {
            <Show value={move || listed.with(|listed| !listed.is_empty())}>
                <List spacing=Space::None>
                    <Text style=TextStyle::CAPTION color=TextColor::Muted>{heading}</Text>
                    <ForEach value={listed}>|id: u64| { row(id) }</ForEach>
                </List>
            </Show>
        }
    };
    view! {
        <List spacing=SECTION_SPACING>
            {section(first, first_ids)}
            {section(second, second_ids)}
            <Show value={none}>
                <Text color=TextColor::Muted @test_id={format!("{prefix}.none")}>
                    "There is nothing else to show."
                </Text>
            </Show>
        </List>
    }
}
