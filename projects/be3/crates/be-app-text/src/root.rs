use be_type_text::{TextBlock, TextContent};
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
use be_sdk_beui::{Creation, Editor, EditorExt, Loaded, PeopleBar, no_picture_while};
use beui::NodeId;
use beui::reactive::*;
use beui::styled::*;
use uuid::Uuid;

use crate::hex::HexView;

use state::State;
use surface::{PreviewSurface, TextSurface};
use toolbar::{
    FormatBar, SettingsDialog, format_actions, format_bar_shown, insert_action, menu_actions,
};

const TEXT: &str = "text";
const FORMAT: &str = "format";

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

    #[component]
    fn Preview(editor: Editor) -> NodeId {
        view! {
            <Loaded label="Loading the text">
                <TextPreview editor={editor} />
            </Loaded>
        }
    }

    async fn create_block(creation: Creation) -> Result<Uuid, String> {
        Ok(creation.create(&TextContent::default()))
    }
}

/// The text as a picture of it, from its start: it says nothing of where anybody is in it.
#[component]
fn TextPreview(editor: Editor) -> NodeId {
    let state = State::new(editor);
    let empty = (editor.content_signal::<TextContent>(editor.block_id()))
        .project(|text| TextBlock::body(text).is_none_or(|body| body.len() == 0));
    no_picture_while(move || empty.get());
    view! {
        <PreviewSurface state={state} />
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
                title="Format"
                placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Start)}
            >
                <FormatBar state={state} insert={insert.clone()} formats={formats.clone()} />
            </DockBar>
        }
    };
    let placed = state.placed();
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
            <Show value={move || !state.hex_view.get()}>
                <PeopleBar
                    editor
                    parent=TEXT
                    placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::End)}
                    placed
                    go={move |client: u64| state.go_to(client)}
                />
            </Show>
        </Docking>
    }
}
