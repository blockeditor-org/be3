//! What a dictionary says of the word looked up from a text's menu.

use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    Anchored, Definition, Definitions, LayerPolicy, LookUp, Meaning, PopupHandle,
};
use beui_view::reactive::*;
use beui_view::types::{Direction, Placement};

use crate::empty_state::LoadingState;
use crate::list::List;
use crate::popover::{PANEL_MAX_WIDTH, PopupFace};
use crate::text::{Text, TextColor, TextSize, TextStyle};
use crate::tokens::{Size, Space};

const PLACEMENT: Placement = Placement::BELOW_START.margin(8);
/// As high as a common word's many meanings make it, with the text it is of still in sight.
const MAX_HEIGHT: Size = Size::Custom(360.0);

/// What the [`LookUp`] of the text's menu it is placed in asked, at what was selected.
#[component]
pub(crate) fn LookUpPopup() -> DynamicSegment<ListItem> {
    let look_up = LookUp::of("LookUpPopup");
    view! {
        <Show value={move || look_up.available()}>||
            <unstyled::Popover label={look_up.text()} open={look_up.open()}>||
                <List spacing=Space::None>
                    <Anchored
                        anchor={look_up.anchor()}
                        placement=PLACEMENT
                        policy=LayerPolicy::Pass
                        open={look_up.open()}
                    >|popup: PopupHandle|
                        <PopupFace popup max_width=PANEL_MAX_WIDTH max_height=MAX_HEIGHT>||
                            <unstyled::PopoverContent>
                                <LookedUp look_up />
                            </unstyled::PopoverContent>
                        </PopupFace>
                    </Anchored>
                </List>
            </unstyled::Popover>
        </Show>
    }
}

#[component]
fn LookedUp(look_up: LookUp) -> NodeId {
    let definitions = look_up.definitions();
    let failed = |(error, _): (String, ErrorBoundary)| {
        view! {
            <Text color=TextColor::Muted>{error}</Text>
        }
    };
    let waiting = |_: Pending| {
        view! {
            <LoadingState label="Looking it up…" />
        }
    };
    view! {
        <List spacing=Space::None>
            <Errored fallback={failed}>||
                <Loading fallback={waiting}>||
                    <Said text={look_up.text()} definitions />
                </Loading>
            </Errored>
        </List>
    }
}

/// What the dictionary says of `text`, where it loads until it does.
#[component]
fn Said(text: ReadSignal<String>, definitions: AsyncMemo<Definitions>) -> NodeId {
    let said = create_memo(move || definitions.with(|said| said.clone().unwrap_or_default()));
    let entries = create_memo(move || {
        said.with(|said| {
            let words = said.entries.iter().map(|entry| &entry.word);
            let before = std::iter::once(None).chain(words.map(Some));
            let entries = said.entries.iter().zip(before);
            entries
                .map(|(entry, before)| (before != Some(&entry.word), entry.clone()))
                .collect::<Vec<_>>()
        })
    });
    let credit = create_memo(move || said.with(|said| said.credit.clone()));
    let lacking = create_memo(move || {
        let text = text.get();
        format!("“{text}” isn't in the English dictionary.")
    });
    view! {
        <List spacing=Space::Lg>
            <Show value={move || entries.with(Vec::is_empty)}>
                <Text>{lacking}</Text>
            </Show>
            <ForEach value={entries}>|(names, entry): (bool, Definition)|
                <Entry names entry />
            </ForEach>
            <Text size=TextSize::Small color=TextColor::Muted>{credit}</Text>
        </List>
    }
}

/// What a word means as one part of speech, under the word where it `names` it: the one before may
/// be of the same.
#[component]
fn Entry(names: bool, entry: Definition) -> NodeId {
    let Definition { word, part, meanings } = entry;
    let several = meanings.len() > 1;
    let numbered: Vec<(usize, Meaning)> = meanings.into_iter().enumerate().collect();
    view! {
        <List spacing=Space::Sm>
            <List spacing=Space::None>
                {names.then(|| view! {
                    <Text style=TextStyle::HEADING>{word}</Text>
                })}
                <Text size=TextSize::Detail color=TextColor::Muted>{part.name()}</Text>
            </List>
            <ForEach value={numbered}>|(index, meaning): (usize, Meaning)|
                <List direction=Direction::Horizontal spacing=Space::Sm>
                    {several.then(|| view! {
                        <Text color=TextColor::Muted>{format!("{}.", index + 1)}</Text>
                    })}
                    <ListItem grow=1.0>
                        <List spacing=Space::Xs2>
                            <Text>{meaning.text.clone()}</Text>
                            <ForEach value={meaning.examples.clone()}>|example: String|
                                <Text size=TextSize::Detail color=TextColor::Muted italic=true>
                                    {example}
                                </Text>
                            </ForEach>
                        </List>
                    </ListItem>
                </List>
            </ForEach>
        </List>
    }
}
