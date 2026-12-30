use be_type_text::TextContent;
#[cfg(test)]
mod tests;

pub(crate) mod embeds;
mod large_embed;
mod position;
pub(crate) mod state;
mod surface;
mod toolbar;

use be_sdk_beui::beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab, Docking, DockingLayout,
};
use be_sdk_beui::{Creation, Editor, EditorExt, LiveExt, Loaded, PeopleBar};
use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;
use uuid::Uuid;

use crate::hex::HexView;

use state::State;
use surface::TextSurface;
use toolbar::{
    FormatBar, SettingsDialog, format_actions, format_bar_shown, insert_action, menu_actions,
};

const TEXT: &str = "text";
const FORMAT: &str = "format";
const PEOPLE: &str = "people";

pub struct TextRoot;

#[component]
impl be_sdk_beui::BeuiRoot for TextRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <TextEditor editor={editor} />
            </Root>
        }
    }

    fn create_block(creation: &Creation) -> Result<Uuid, String> {
        Ok(creation.create(&TextContent::default()))
    }
}

#[component]
pub fn TextEditor(editor: Editor) -> NodeId {
    let state = State::new(editor);
    position::keep_position(state);

    let content = NodeRef::new();
    editor.frame(&content);
    action_scope(&content);
    let insert = insert_action(state);
    let formats = format_actions(state);

    let format_bar = format_bar_shown(state);
    let layout = DockingLayout::<&'static str>::new();

    let text_surface = move || {
        view! {
            <TextSurface state={state} content />
        }
    };
    let settings = create_signal(false);
    menu_actions(state, settings, &insert);
    let format_bar_body = move || {
        let (insert, formats) = (insert.clone(), formats.clone());
        view! {
            <DockBar
                id=FORMAT
                parent=TEXT
                placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Start)}
            >
                <FormatBar state={state} insert={insert.clone()} formats={formats.clone()} />
            </DockBar>
        }
    };
    let chrome = editor.chrome_shown().signal();
    let people = create_memo(move || {
        chrome.get() && !state.hex_view.get() && state.people.with(|people| !people.is_empty())
    });
    let placed = create_memo(move || {
        let remote = state.remote_cursors.get().into_iter();
        remote
            .map(|(person, _)| person.client)
            .collect::<Vec<u64>>()
    });
    let people_bar = move || {
        view! {
            <DockBar
                id=PEOPLE
                parent=TEXT
                placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::End)}
            >
                <PeopleBar
                    people={state.people}
                    placed
                    go={move |client: u64| state.go_to(client)}
                />
            </DockBar>
        }
    };
    view! {
        <Docking layout focus=TEXT>
            <DockPane id="text" locked=true bare=true>
                <DockTab id=TEXT title="Text">
                    <List @node_ref=&content spacing=Space::None>
                        <SettingsDialog state={state} open={settings} />
                        <ListItem grow=1.0>
                            <Loaded label="Loading the text">|| {
                                editor.content_signal::<TextContent>(editor.block_id());
                                view! {
                                    <Show value={state.hex_view} fallback={text_surface}>
                                        <HexView state={state} />
                                    </Show>
                                }
                            }</Loaded>
                        </ListItem>
                    </List>
                </DockTab>
            </DockPane>
            <Show value={format_bar} then={move |_| format_bar_body()} />
            <Show value={people} then={move |_| people_bar()} />
        </Docking>
    }
}
