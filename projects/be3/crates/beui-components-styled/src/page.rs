use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Direction, Extent};

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::scroll::Scroll;
use crate::text::{Text, TextStyle};
use crate::tokens::{Padding, Space};

const WIDTH: f32 = 680.0;
const NARROW_WIDTH: f32 = 420.0;
const INSET: Space = Space::Xl2;
const SMALL_INSET: Space = Space::Lg;
const SMALL_BELOW: f32 = 480.0;
const PADDING_VERTICAL: Space = Space::Xl3;
const PAGE_SPACING: Space = Space::Xl3;
const SECTION_SPACING: Space = Space::Md;
const CONTENT_SPACING: Space = Space::Lg;
const ACTION_SPACING: Space = Space::Md;
const HEADING_SPACING: Space = Space::Xs2;
const GROUPED_HEADING_INSET: Padding = Padding::horizontal(Space::Xs);
const SECTION_TITLE: TextStyle = TextStyle::BODY.bold().heading(2);

/// A page of an app: its title and description over its sections, inset from the edges, no
/// wider than reads well and scrolling as a whole. `actions` are what is done to the whole page,
/// beside its title. `narrow` is for a page that is one short form, such as a sign-in. What is inside asks the page's width with `narrower_than`.
#[component]
pub fn Page(
    #[prop(default = String::new())] title: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] narrow: bool,
    #[prop(default = Children::default())] actions: Children<ListItem>,
    #[prop(children)] sections: Build<Children<ListItem>>,
) -> NodeId {
    let content = match narrow {
        true => NARROW_WIDTH,
        false => WIDTH,
    };
    view! {
        <unstyled::Container>|size| {
            let padding = create_memo(move || match size.get().x < SMALL_BELOW {
                true => Padding::symmetric(SMALL_INSET, PADDING_VERTICAL),
                false => Padding::symmetric(INSET, PADDING_VERTICAL),
            });
            view! {
                <Scroll>
                    <Frame padding align={Align2::new(Align::Center, Align::Start)}>
                        <Frame width={Extent::at_most(content)}>
                            <unstyled::Container>|_size|
                                <List spacing=PAGE_SPACING>
                                    <Heading
                                        style=TextStyle::TITLE
                                        inset=Padding::ZERO
                                        title
                                        description
                                        actions
                                    />
                                    {sections.call()}
                                </List>
                            </unstyled::Container>
                        </Frame>
                    </Frame>
                </Scroll>
            }
        }</unstyled::Container>
    }
}

/// A titled part of a page. `grouped` puts its rows (`SettingsRow`, `Table`) together on one
/// bordered surface, each filling it from edge to edge.
#[component]
pub fn Section(
    #[prop(default = String::new())] title: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] grouped: bool,
    children: Children<ListItem>,
) -> NodeId {
    let inset = match grouped {
        true => GROUPED_HEADING_INSET,
        false => Padding::ZERO,
    };
    let content = match grouped {
        true => view! {
            <Frame fill=ColorRole::Surface border={Border::DEFAULT} radius=Radius::Lg>
                <List spacing=Space::None>{children}</List>
            </Frame>
        },
        false => view! {
            <List spacing=CONTENT_SPACING>{children}</List>
        },
    };
    view! {
        <List spacing=SECTION_SPACING>
            <Heading style=SECTION_TITLE inset title description />
            {content}
        </List>
    }
}

/// A title over its description, with `actions` beside them, which leaves no
/// gap in the list around it while it has none of them.
#[component]
fn Heading(
    style: TextStyle,
    inset: Padding,
    title: Prop<String>,
    description: Prop<String>,
    #[prop(default = Children::default())] actions: Children<ListItem>,
) -> DynamicSegment<ListItem> {
    let title = create_memo(move || title.get());
    let description = create_memo(move || description.get());
    let acts = !actions.is_empty();
    let actions = Build::new(move || actions).once();
    let titled = create_memo(move || !title.with(String::is_empty));
    let described = create_memo(move || !description.with(String::is_empty));
    view! {
        <Show value={move || acts || titled.get() || described.get()}>
            <Frame padding=inset>
                <List direction=Direction::Horizontal align=Align::Center spacing=ACTION_SPACING>
                    <ListItem grow=1.0>
                        <List spacing=HEADING_SPACING>
                            <Show value={titled}>
                                <Text style>{title}</Text>
                            </Show>
                            <Show value={described}>
                                <Text style=TextStyle::CAPTION>{description}</Text>
                            </Show>
                        </List>
                    </ListItem>
                    {actions.call()}
                </List>
            </Frame>
        </Show>
    }
}
