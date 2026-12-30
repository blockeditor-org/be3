use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{Arrival, EditorExt, LiveExt, OpenRequest, be_sdk_ui::BlockLabel, keep};
use be_type_image::BlobFile as _;
use be_type_image::ImageContent;
use beui::NodeId;
use beui::clipboard::ClipBlock;
use beui::drag;
use beui::reactive::*;
use beui::styled::*;
use beui_text_editor_core::{CursorLeftRightStop, EditorCommand};

use super::embeds::ResolvedEmbed;
use super::large_embed::{LargeEmbed, embed_previews};
use super::position::bring_unplaced_caret_in_view;
use super::state::{FocusedEmbed, State};
use beui::{Align, PickedFile, Pos2};

/// The blocks the text embeds, which follow what it says.
fn widgets_of(state: State) -> Memo<Vec<TextWidget>> {
    create_effect(move || {
        state.text.content().track();
        state.refresh_embeds();
    });
    let embeds = state.embeds;
    create_memo(move || {
        let embeds = embeds.get();
        embeds.iter().map(ResolvedEmbed::widget).collect()
    })
}

/// The text as `TextSurface` shows it, with nothing in it to press.
#[component]
pub(crate) fn PreviewSurface(state: State) -> NodeId {
    let widgets = widgets_of(state);
    let embed_row = move |widget: usize| {
        view! {
            <LargeEmbed state widget />
        }
    };
    view! {
        <TextArea
            state={state.text}
            widgets={widgets}
            read_only=true
            line_numbers={state.line_numbers}
            keyboard_on_focus=false
            block={embed_row}
        />
    }
}

#[component]
pub(crate) fn TextSurface(state: State, content: NodeRef) -> NodeId {
    let widgets = widgets_of(state);
    let cursors = state.text.cursors();
    let remote_cursors = create_memo(move || {
        cursors.track();
        // Where theirs is may be in what is yet to be heard of the text.
        state.text.content().track();
        let people = state.people.get();
        be_sdk_text::remote_carets(
            state.text,
            people
                .into_iter()
                .map(|(person, cursor)| (cursor.caret, person.color)),
        )
    });
    let surface = NodeRef::new();
    let site = use_drop_site(
        Func::new(move |arrival: Arrival| {
            state.editable().get_untracked() && arrival.blocks_into(state.block_id).is_some()
        }),
        Func::new(move |_: Arrival| {
            drag::custom(surface, move |_, at| untrack(|| drop_target(state, at.pos)))
        }),
        Callback::new(move |(arrival, byte): (Arrival, usize)| {
            embed_blocks(state, &arrival.blocks().unwrap_or_default(), byte);
        }),
    );
    let drop_caret = site.over;
    let embed_row = move |widget: usize| {
        view! {
            <LargeEmbed state widget />
        }
    };
    let open_row = move |widget: usize| {
        view! {
            <OpenEmbed state widget />
        }
    };

    let visible = state.editor.visible().signal();
    create_effect_on(
        move || {
            state.text.cursors().track();
            visible.get()
        },
        move |&visible, _| state.publish_cursor(visible),
    );
    select_where_opened(state);
    caret_when_given_the_keyboard(state, content, surface);
    view! {
        <TextArea
            state={state.text}
            widgets={widgets}
            remote_cursors={remote_cursors}
            drop_caret={drop_caret}
            read_only={move || !state.editable().get()}
            placeholder={move || match state.editable().get() {
                true => "Start writing".to_owned(),
                false => String::new(),
            }}
            line_numbers={state.line_numbers}
            scroll_past_end=true
            @node_ref={&surface}
            keyboard_on_focus=false
            @test_id={"text.surface"}
            on_widget_press={move |widget: Option<usize>| match widget {
                Some(widget) => focus_embed(state, widget),
                None => {
                    state.leave_embed();
                    false
                }
            }}
            on_image_paste={move |image: PickedFile| paste_image(state, image)}
            block={embed_row}
            selected_widget={open_row}
        />
    }
}

/// A text given the keyboard (its tab shown, a double click on it in the files, an editor that just
/// made it, as a deck's "Add notes" does) puts its caret in the text, so typing starts there: where
/// it was, or, if nobody ever placed it, in the first line in view. It watches this instance's own views (`Editor::has_keyboard`), not the app's: every text of the app shares one
/// document, and another text taking the caret would take the keyboard from this one.
fn caret_when_given_the_keyboard(state: State, content: NodeRef, surface: NodeRef) {
    let keyboard = state.editor.has_keyboard();
    let editable = state.editable();
    let armed = StoredCell::new(false);
    let unseen = create_signal(false);
    create_effect(move || {
        let given = keyboard.get();
        let editable = editable.get();
        state.text.content().track();
        if !given {
            state.inner().had_keyboard.set(false);
            armed.set(false);
            unseen.set(false);
            return;
        }
        if !state.inner().had_keyboard.replace(true) {
            armed.set(true);
        }
        untrack(|| {
            if !armed.get() || !editable || !state.text.loaded() {
                return;
            }
            armed.set(false);
            let empty = state.text.bytes().is_empty();
            // The text's scroll has the focus where the window gave it to its first focusable (a
            // window that has just taken the keyboard does), which is not the person's choice, and
            // in an empty text nothing is; a field or an embed they pressed into is. The focus may
            // still be in another text, whose window had the keyboard before this one's.
            let focus_in = |node: NodeRef| node.try_get().and_then(kept_focus_within).is_some();
            let find = state.text.find_open().get_untracked();
            let chosen = !empty && focus_in(content) && (find || !focus_in(surface));
            if !chosen && state.entered.get_untracked().child().is_none() {
                state.text.focus();
                unseen.set(true);
            }
        });
    });
    // Once it is laid out, scrolled where it was left.
    let scrolled = state.text.scrolled();
    let restored = state.position_restored;
    create_effect(move || {
        scrolled.track();
        if !unseen.get() || !restored.get() || scrolled.with(Option::is_none) {
            return;
        }
        untrack(|| {
            if state.text.pending_scroll().is_none() {
                unseen.set(false);
                bring_unplaced_caret_in_view(state);
            }
        });
    });
}

#[component]
fn OpenEmbed(state: State, widget: usize) -> NodeId {
    let target = state
        .embeds
        .get_untracked()
        .get(widget)
        .map(|embed| (embed.id, embed.block_type));
    view! {
        <List spacing=Space::None align=Align::Start>
            <Frame padding={Padding::ZERO.top(Space::Sm)}>
                <Button
                    label="Edit"
                    @test_id={"text.embed.open"}
                    on_click={move || {
                        if let Some((id, block_type)) = target {
                            state.editor.open(OpenRequest::of(id, block_type));
                        }
                    }}
                />
            </Frame>
        </List>
    }
}

fn focus_embed(state: State, widget: usize) -> bool {
    let embeds = state.embeds.get_untracked();
    let Some(embed) = embeds.get(widget) else {
        return false;
    };
    if !embed.available {
        return false;
    }
    let key = FocusedEmbed {
        id: embed.id,
        widget,
    };
    if !embed_previews(state, key) {
        state.enter_embed(key);
    }
    true
}

/// The byte of the text an embed dropped at `at`, in the window's points, goes in at.
fn drop_target(state: State, at: Pos2) -> Option<usize> {
    let byte = state.text.byte_at(at)?;
    let position = state
        .text
        .with_core(|core| core.cursor_stop(byte, CursorLeftRightStop::UnicodeGraphemeCluster));
    state.text.with_core(|core| core.position_index(position))
}

/// Embeds `blocks` in the text at `byte`, after one another.
fn embed_blocks(state: State, blocks: &[ClipBlock], byte: usize) {
    let position = state.text.with_core(|core| core.position(byte));
    state.text.execute(EditorCommand::SetSelection {
        anchor: position,
        focus: position,
    });
    let types = state.editor.block_types().current();
    for block in blocks {
        let name = match state.editor.info(block.id).current() {
            Some(info) => info.label(types.as_ref()).name,
            None => BlockLabel::new(types.as_ref(), block.block_type, None, false).name,
        };
        state.embed(block.id, block.block_type, &name);
    }
    state.text.reveal_cursor();
}

fn paste_image(state: State, file: PickedFile) {
    let image = be_type_image::ImageFile::from_file(file.name, file.data);
    let source_name = image.header().source_name.clone();
    let id = state.create_image_block(&image);
    state.embed(id, ImageContent::CONTENT_TYPE, &source_name);
}

/// Opened at a search hit's place (`editor-event.reveal`), the text selects the first place its
/// matched words occur and brings it into view, once the content has loaded and the position it
/// was left at is back, so the place it was opened at wins over it.
fn select_where_opened(state: State) {
    let (loaded, restored) = (state.loaded, state.position_restored);
    let content = state.text.content();
    // The text must be read and in the editor (its snapshot loaded), and its saved position back.
    let ready = create_memo(move || {
        content.track();
        loaded.get() && restored.get() && state.text.loaded()
    });
    create_effect(move || {
        if !ready.get() {
            return;
        }
        // The place is heard once, its words found or not, so a later edit never selects them.
        keep(state.editor.on_reveal(move |at| {
            // A text block is one document: a hit in any other is not this editor's to show.
            if !at.key.is_empty() {
                return;
            }
            if let Some(found) = find_words(&state.text.bytes(), &at.text) {
                state.text.select(found);
                state.text.reveal_cursor();
            }
        }));
    });
}

/// Where `words` first occur in `text` as whole words, compared as the search index compares
/// them (`be_lib_search::fold`: Unicode case and compatibility folded), so a hit on "late" never
/// selects inside "chocolate".
pub(crate) fn find_words(text: &[u8], words: &str) -> Option<std::ops::Range<usize>> {
    let wanted: Vec<String> = be_lib_graphemes::words(words.as_bytes())
        .map(|range| be_lib_search::fold(&words[range]))
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let text = std::str::from_utf8(text).ok()?;
    let found: Vec<(std::ops::Range<usize>, String)> = be_lib_graphemes::words(text.as_bytes())
        .map(|range| {
            let folded = be_lib_search::fold(&text[range.clone()]);
            (range, folded)
        })
        .collect();
    found.windows(wanted.len()).find_map(|run| {
        run.iter()
            .zip(&wanted)
            .all(|((_, folded), wanted)| folded == wanted)
            .then(|| run[0].0.start..run[run.len() - 1].0.end)
    })
}
