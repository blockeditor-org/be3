use be_block_content::presence::UserActive;
use beui::dock::styled::{DockBarGrip, DockBarSurface};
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

/// Someone else who looks at the editor's block, and the colour all that shows them is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// What `editor.peers` tells their presence by.
    pub client: u64,
    pub color: Color32,
    color_name: &'static str,
}

/// Each of `present` in a colour of their own while there are enough. It follows from their
/// numbers, so that they mostly have the same one on every device.
fn colored(mut present: Vec<u64>) -> Vec<Person> {
    present.sort_unstable();
    let mut taken = [0; COLORS.len()];
    present
        .into_iter()
        .map(|client| {
            let first = (client % COLORS.len() as u64) as usize;
            let nearest = (first..COLORS.len()).chain(0..first);
            let color = nearest.min_by_key(|color| taken[*color]);
            let color = color.expect("there are colours");
            taken[color] += 1;
            let (color_name, color) = COLORS[color];
            Person {
                client,
                color,
                color_name,
            }
        })
        .collect()
}

pub(crate) fn people(editor: Editor) -> Memo<Vec<Person>> {
    let active = editor.peers::<UserActive>().signal();
    create_memo(move || colored(active.get().into_iter().map(|(client, _)| client).collect()))
}

/// Who else is in the document, for a bar of the editor's dock: pressing one of those `placed`,
/// who have said where they are, goes to them.
#[component]
pub fn PeopleBar(people: Memo<Vec<Person>>, placed: Memo<Vec<u64>>, go: Callback<u64>) -> NodeId {
    let clients = create_memo(move || {
        let clients = people.get().into_iter().map(|person| person.client);
        clients.collect::<Vec<u64>>()
    });
    view! {
        <DockBarSurface label="People here" @test_id={"editor.people"}>||
            <Frame @test_id={"editor.people.grip"}>
                <DockBarGrip />
            </Frame>
            <ForEach value={clients}>|client: u64| {
                let person = create_memo(move || {
                    people.get().into_iter().find(|person| person.client == client)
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

#[cfg(test)]
mod tests;
