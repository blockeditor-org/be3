use be_block_content::presence::{PresenceKind, UserActive};
use beui::dock::styled::{DockBarGrip, DockBarSurface};
use beui::dock::{DockBar, DockBarPlacement, DockNode};
use beui::reactive::*;
use beui::styled::*;
use beui::{Color32, NodeId};

use crate::{Editor, LiveExt};

const COLORS: [(&str, Color32); 8] = [
    ("red", Color32::from_rgb(224, 82, 82)),
    ("orange", Color32::from_rgb(230, 140, 50)),
    ("yellow", Color32::from_rgb(214, 179, 41)),
    ("green", Color32::from_rgb(84, 171, 90)),
    ("teal", Color32::from_rgb(46, 173, 168)),
    ("blue", Color32::from_rgb(74, 134, 227)),
    ("purple", Color32::from_rgb(150, 100, 214)),
    ("pink", Color32::from_rgb(224, 104, 168)),
];

/// Someone else who looks at the editor's block, and the colour all that shows them is in, on every
/// device: of their own while no more are in the block than there are colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// What `editor.peers` tells their presence by.
    pub client: u64,
    pub color: Color32,
    color_name: &'static str,
}

/// Who else looks at the editor's block, and what they show there of kind `P`.
pub(crate) fn people<P>(editor: Editor) -> Memo<Vec<(Person, P)>>
where
    P: PresenceKind + Clone + PartialEq + 'static,
{
    let looking = editor.peers::<UserActive>().signal();
    let peers = editor.peers::<P>().signal();
    create_memo(move || {
        let looking = looking.get();
        let mut people = peers.get();
        people.retain(|peer| looking.iter().any(|looking| looking.client == peer.client));
        people.sort_unstable_by_key(|peer| peer.seat);
        let people = people.into_iter().map(|peer| {
            let (color_name, color) = COLORS[peer.seat as usize % COLORS.len()];
            let person = Person {
                client: peer.client,
                color,
                color_name,
            };
            (person, peer.shown)
        });
        people.collect()
    })
}

/// The bar of an editor's dock that shows who else is in its block, over its tab `parent`, while
/// anyone is: pressing one of those `placed`, who have said where they are, goes to them.
#[component]
pub fn PeopleBar(
    editor: Editor,
    parent: &'static str,
    placement: DockBarPlacement,
    placed: Memo<Vec<u64>>,
    go: Callback<u64>,
) -> DynamicSegment<DockNode> {
    let people = people::<UserActive>(editor);
    let chrome = editor.chrome_shown().signal();
    let shown = create_memo(move || chrome.get() && people.with(|people| !people.is_empty()));
    view! {
        <Show value={shown}>
            <DockBar id="people" parent placement>
                <People people placed go />
            </DockBar>
        </Show>
    }
}

#[component]
fn People(
    people: Memo<Vec<(Person, UserActive)>>,
    placed: Memo<Vec<u64>>,
    go: Callback<u64>,
) -> NodeId {
    let clients = create_memo(move || {
        let clients = people.get().into_iter().map(|(person, _)| person.client);
        clients.collect::<Vec<u64>>()
    });
    view! {
        <DockBarSurface label="People here" @test_id={"editor.people"}>||
            <Frame @test_id={"editor.people.grip"}>
                <DockBarGrip />
            </Frame>
            <ForEach value={clients}>|client: u64| {
                let person = create_memo(move || {
                    let mut people = people.get().into_iter().map(|(person, _)| person);
                    people.find(|person| person.client == client)
                });
                let away = create_memo(move || !placed.with(|placed| placed.contains(&client)));
                let label = create_memo(move || {
                    let name = person.get().map_or("", |person| person.color_name);
                    match away.get() {
                        true => format!("The person in {name}"),
                        false => format!("Go to the person in {name}"),
                    }
                });
                let fill = create_memo(move || {
                    let color = person.get().map_or(Color32::TRANSPARENT, |person| person.color);
                    ColorRole::Custom(color.into())
                });
                view! {
                    <Button
                        icon_only=true
                        label={label}
                        disabled={away}
                        leading={view! {
                            <Frame
                                width=Size::Xs
                                height=Size::Xs
                                radius=Radius::Full
                                fill={fill}
                                opacity={move || if away.get() { 0.3 } else { 1.0 }}
                                border={Border::DEFAULT}
                            />
                        }}
                        @test_id={format!("editor.people.{client}")}
                        on_click={move || go.call(client)}
                    />
                }
            }</ForEach>
        </DockBarSurface>
    }
}
