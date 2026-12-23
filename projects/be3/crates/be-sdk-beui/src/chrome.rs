use beui::canvas::{Interactive, Portal};
use beui::reactive::*;
pub use beui::styled::theme::NARROW_WIDTH;
use beui::styled::place::{Place, provide_place};
use beui::styled::*;
use beui::{Align, Direction};
use beui::{NodeId, Vec2};

pub use beui::dock::SIDE_PANEL_WIDTH;

const BAND_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Md);
const BAND_SPACING: Space = Space::Md;

#[derive(Clone, Copy)]
struct ChromeLayout {
    narrow: Memo<bool>,
}

pub fn narrow_chrome() -> Memo<bool> {
    match use_context::<ChromeLayout>() {
        Some(layout) => layout.narrow,
        None => create_memo(|| false),
    }
}

#[component]
pub(crate) fn ChromeRoot(#[prop(children)] content: Build<NodeId>) -> NodeId {
    view! {
        <Container>|_size: ReadSignal<Vec2>| {
            provide_context(ChromeLayout {
                narrow: narrower_than(NARROW_WIDTH),
            });
            content.call()
        }</Container>
    }
}

/// A band of tools over an editor's content. A press on it leaves the focus where it was (a text
/// field in it takes it), and a view that starts with it opens with nothing focused, as with a
/// `ToolPill`.
#[component]
pub fn Toolbar(
    #[prop(default = true)] shown: Prop<bool>,
    #[prop(default = BAND_SPACING)] spacing: Prop<Space>,
    #[prop(default = false)] fit: Prop<bool>,
    #[prop(children)] children: Build<Children<ListItem>>,
) -> DynamicSegment<ListItem> {
    provide_place(Place::Bar);
    let row = NodeRef::new();
    arrow_focus(row, Direction::Horizontal);
    view! {
        <ToolbarFrame shown fit>
            <List
                @node_ref=&row
                direction=Direction::Horizontal
                align=Align::Center
                spacing={spacing}
                children={children.call()}
            />
        </ToolbarFrame>
    }
}

#[component]
fn ToolbarFrame(shown: Prop<bool>, fit: Prop<bool>, children: NodeId) -> DynamicSegment<ListItem> {
    let squeezed = narrow_chrome();
    let narrow = create_memo(move || squeezed.get() && !fit.get());
    let spread = create_memo(move || (!narrow.get()).then_some(children));
    let scrolled = create_memo(move || narrow.get().then_some(children));
    let roomy = move || {
        view! {
            <Frame padding=BAND_PADDING>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <ListItem grow=1.0>
                        <Portal node={spread} />
                    </ListItem>
                </List>
            </Frame>
        }
    };
    view! {
        <KeepAlive>
            <Show value={shown}>
                <Kept>
                    <Interactive press_focus=false>
                        <Frame fill=ColorRole::Surface>
                            <List spacing=Space::None>
                                <Show value={narrow} fallback={roomy}>
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=Space::None
                                    >
                                        <ListItem grow=1.0>
                                            <Scroll direction=Direction::Horizontal>
                                                <ListItem grow=1.0>
                                                    <Frame padding=BAND_PADDING>
                                                        <Portal node={scrolled} />
                                                    </Frame>
                                                </ListItem>
                                            </Scroll>
                                        </ListItem>
                                    </List>
                                </Show>
                                <Separator />
                            </List>
                        </Frame>
                    </Interactive>
                </Kept>
            </Show>
        </KeepAlive>
    }
}
