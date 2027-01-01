use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Align2, Direction, Justify, KeptClear, NodeId, Vec2};

const WIDTH: Size = Size::Custom(460.0);
/// Below this width a page is a phone's: from its top, with what goes on from it along its bottom.
const SMALL_BELOW: f32 = 560.0;
const INSET: Space = Space::Xl2;
const SMALL_INSET: Space = Space::Lg;
const SPACING: Space = Space::Xl2;

/// As tall as what `size` is the size of, or taller with what it holds: of what a `Scroll` stands in,
/// not of the `Scroll`, which reaches out under the system's bars.
pub(crate) fn filling(size: ReadSignal<Vec2>) -> Memo<Length> {
    create_memo(move || Length::AtLeast(Size::Custom(size.get().y)))
}

/// How far a page keeps from the edges of a room of `size`.
pub(crate) fn inset(size: ReadSignal<Vec2>) -> Memo<Padding> {
    create_memo(move || {
        Padding::all(match size.get().x < SMALL_BELOW {
            true => SMALL_INSET,
            false => INSET,
        })
    })
}

/// One of the pages the person goes through one after the other, from the first of this device's
/// accounts to its files: a way `back`, a title and what the page asks, over its content and the
/// `actions` that go on from it, which stay in view as the content scrolls. In the middle of a room
/// with some to spare; from the top of a narrow one, with its actions along the bottom.
#[component]
pub fn StepPage(
    title: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    /// Where the button before the title leads, and the system's back.
    back: Option<Callback<()>>,
    #[prop(children)] content: Build<Children<ListItem>>,
    actions: Option<Build<Children<ListItem>>>,
) -> NodeId {
    let description = description.memo();
    let acts = actions.is_some();
    let back = back.map(|back| {
        view! {
            <BackButton label="Back" on_click={back} />
        }
    });
    view! {
        <Container>|size| {
            let small = create_memo(move || size.get().x < SMALL_BELOW);
            let around = inset(size);
            let padding = create_memo(move || match acts {
                // The actions keep as far from the content as from the edges.
                true => around.get().bottom(Space::None),
                false => around.get(),
            });
            view! {
                <List
                    justify={move || match small.get() {
                        true => Justify::Start,
                        false => Justify::Center,
                    }}
                    spacing=Space::None
                >
                    <ListItem
                        grow={move || match small.get() {
                            true => 1.0,
                            false => 0.0,
                        }}
                        shrink=1.0
                    >
                        <Scroll fit=true>
                            <Frame padding align={Align2::new(Align::Center, Align::Start)}>
                                <Frame width={Length::AtMost(WIDTH)}>
                                    <Container>|_size|
                                        <List spacing=SPACING>
                                            <List spacing=Space::Sm>
                                                <List
                                                    direction=Direction::Horizontal
                                                    align=Align::Center
                                                    spacing=Space::Sm
                                                >
                                                    {back}
                                                    <ListItem grow=1.0>
                                                        <Text style=TextStyle::PAGE>{title}</Text>
                                                    </ListItem>
                                                </List>
                                                <Show
                                                    value={move || !description.with(String::is_empty)}
                                                >
                                                    <Text color=TextColor::Muted>
                                                        {description}
                                                    </Text>
                                                </Show>
                                            </List>
                                            {content.call()}
                                        </List>
                                    </Container>
                                </Frame>
                            </Frame>
                        </Scroll>
                    </ListItem>
                    {actions.map(|actions| {
                        let buttons = view! {
                            <List spacing=Space::Sm>{actions.call()}</List>
                        };
                        keep_clear(buttons, KeptClear::Control);
                        view! {
                            <Frame
                                padding={around}
                                align={Align2::new(Align::Center, Align::Start)}
                            >
                                <Frame width={Length::AtMost(WIDTH)}>{buttons}</Frame>
                            </Frame>
                        }
                    })}
                </List>
            }
        }</Container>
    }
}
