use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Align2, Direction, Extent, Justify, NodeId};

const GAP: Space = Space::Md;
const BAR: Size = Size::Custom(6.0);

/// Sketches of what can be made here, a tile each: a checklist, a canvas, a text, a picture, a
/// table and a chat, as many as fill the rows. Decoration, which nothing reads out or presses.
#[component]
pub(crate) fn Sketches(columns: usize, rows: usize) -> NodeId {
    let sketches: [fn() -> NodeId; 6] = [
        || {
            view! {
                <ListSketch />
            }
        },
        || {
            view! {
                <CanvasSketch />
            }
        },
        || {
            view! {
                <TextSketch />
            }
        },
        || {
            view! {
                <PictureSketch />
            }
        },
        || {
            view! {
                <TableSketch />
            }
        },
        || {
            view! {
                <ChatSketch />
            }
        },
    ];
    let rows = sketches.chunks(columns).take(rows).map(|row| {
        let tiles = row.iter().map(|sketch| {
            view! {
                <ListItem grow=1.0>
                    <Frame
                        aspect_ratio={Some(4.0 / 3.0)}
                        fill=ColorRole::Surface
                        border={Border::DEFAULT}
                        radius=Radius::Lg
                        padding={Padding::all(Space::Lg)}
                        clip=true
                    >
                        {sketch()}
                    </Frame>
                </ListItem>
            }
        });
        view! {
            <List direction=Direction::Horizontal spacing=GAP>
                {tiles.collect::<Children<ListItem>>()}
            </List>
        }
    });
    view! {
        <Frame inert=true>
            <List spacing=GAP>{rows.collect::<Children<ListItem>>()}</List>
        </Frame>
    }
}

/// A line of text, as wide as `share` of what it is in.
#[component]
fn Line(share: f32, #[prop(default = ColorRole::Track)] fill: ColorRole) -> NodeId {
    view! {
        <Frame align={Align2::START}>
            <Frame
                width={Length::Extent(Extent::fraction(share))}
                height={Length::Size(BAR)}
                radius=Radius::Full
                fill
            />
        </Frame>
    }
}

#[component]
fn ListSketch() -> NodeId {
    let row = |done: bool, share: f32| {
        let (fill, border) = match done {
            true => (ColorRole::Chart1, None),
            false => (ColorRole::None, Some(Border::new(ColorRole::TextMuted))),
        };
        view! {
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Frame
                    width={Length::Size(Size::Custom(14.0))}
                    height={Length::Size(Size::Custom(14.0))}
                    radius=Radius::Sm
                    fill
                    border
                />
                <ListItem grow=1.0>
                    <Line share />
                </ListItem>
            </List>
        }
    };
    view! {
        <List justify=Justify::SpaceBetween spacing=Space::Sm>
            {row(true, 0.8)}
            {row(true, 0.55)}
            {row(false, 0.9)}
            {row(false, 0.65)}
        </List>
    }
}

/// A card of `fill` at the start or the end of a row.
#[component]
fn Placed(end: bool, share: f32, fill: ColorRole) -> NodeId {
    let align = match end {
        true => Align::End,
        false => Align::Start,
    };
    view! {
        <Frame align={Align2::new(align, Align::Stretch)}>
            <Frame width={Length::Extent(Extent::fraction(share))} fill radius=Radius::Md />
        </Frame>
    }
}

#[component]
fn CanvasSketch() -> NodeId {
    view! {
        <List spacing=Space::Sm>
            <ListItem grow=1.0>
                <Placed end=false share=0.5 fill=ColorRole::Chart2 />
            </ListItem>
            <ListItem grow=1.0>
                <Placed end=true share=0.42 fill=ColorRole::Chart3 />
            </ListItem>
        </List>
    }
}

#[component]
fn TextSketch() -> NodeId {
    view! {
        <List justify=Justify::SpaceBetween spacing=Space::Sm>
            <Line share=0.5 fill=ColorRole::TextMuted />
            <Line share=1.0 />
            <Line share=0.92 />
            <Line share=0.97 />
            <Line share=0.6 />
        </List>
    }
}

#[component]
fn PictureSketch() -> NodeId {
    view! {
        <Frame fill=ColorRole::Shade radius=Radius::Md padding={Padding::all(Space::Md)}>
            <List spacing=Space::Sm>
                <List direction=Direction::Horizontal justify=Justify::End spacing=Space::None>
                    <Frame
                        width={Length::Size(Size::Custom(18.0))}
                        height={Length::Size(Size::Custom(18.0))}
                        radius=Radius::Full
                        fill=ColorRole::Chart4
                    />
                </List>
                <ListItem grow=1.0>
                    <List direction=Direction::Horizontal align=Align::End spacing=Space::Xs2>
                        <Hill share=0.55 />
                        <Hill share=1.0 />
                        <Hill share=0.7 />
                    </List>
                </ListItem>
            </List>
        </Frame>
    }
}

/// A hill of a picture, `share` as high as the room for it.
#[component]
fn Hill(share: f32) -> ListItem {
    view! {
        <ListItem grow=1.0>
            <Frame
                height={Length::Extent(Extent::fraction(share))}
                fill=ColorRole::Chart1
                radius=Radius::Full
                corners=CornerSet::TOP
            />
        </ListItem>
    }
}

#[component]
fn TableSketch() -> NodeId {
    let row = |fill: ColorRole| {
        let cells = (0..3).map(|_| {
            view! {
                <ListItem grow=1.0>
                    <Frame fill radius=Radius::Sm />
                </ListItem>
            }
        });
        view! {
            <ListItem grow=1.0>
                <List direction=Direction::Horizontal spacing=Space::Xs2>
                    {cells.collect::<Children<ListItem>>()}
                </List>
            </ListItem>
        }
    };
    view! {
        <List spacing=Space::Xs2>
            {row(ColorRole::Chart5)}
            {row(ColorRole::Track)}
            {row(ColorRole::Track)}
            {row(ColorRole::Track)}
        </List>
    }
}

#[component]
fn ChatSketch() -> NodeId {
    view! {
        <List spacing=Space::Sm>
            <ListItem grow=1.0>
                <Placed end=false share=0.7 fill=ColorRole::Track />
            </ListItem>
            <ListItem grow=1.0>
                <Placed end=true share=0.55 fill=ColorRole::Chart6 />
            </ListItem>
            <ListItem grow=1.0>
                <Placed end=false share=0.45 fill=ColorRole::Track />
            </ListItem>
        </List>
    }
}
