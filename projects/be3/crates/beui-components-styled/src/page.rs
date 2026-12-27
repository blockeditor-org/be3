use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Extent};

use crate::border::Separator;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::scroll::Scroll;
use crate::text::{Text, TextStyle};
use crate::theme::{Density, provide_density, use_density};
use crate::tokens::{Padding, Space};

const WIDTH: f32 = 680.0;
const NARROW_WIDTH: f32 = 420.0;
const INSET: Space = Space::Xl2;
const SMALL_INSET: Space = Space::Lg;
const SMALL_BELOW: f32 = 480.0;
const PADDING_VERTICAL: Space = Space::Xl2;
const PAGE_SPACING: Space = Space::Xl3;
const SECTION_SPACING: Space = Space::Md;
const CONTENT_SPACING: Space = Space::Lg;
const HEADING_SPACING: Space = Space::Sm;
const GROUPED_HEADING_INSET: Padding = Padding::horizontal(Space::Xs);
const LINE_PADDING: Padding = Padding::horizontal(Space::Xl);
const SECTION_TITLE: TextStyle = TextStyle::HEADING.bold();

/// A page of an app: its title and description over its sections, inset from the edges, no
/// wider than reads well and scrolling as a whole. A `ListItem sticky=true` in it, filled so what
/// passes under it is hidden, stays in view above a long list. `narrow` is for a page that asks
/// one thing, such as signing in or choosing an account: it has the window to itself, so in a small one
/// what it holds is as large as on a phone. What is inside asks the page's width
/// with `narrower_than`.
#[component]
pub fn Page(
    #[prop(default = String::new())] title: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] narrow: bool,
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
            if narrow {
                let around = use_density();
                provide_density(create_memo(move || match size.get().x < SMALL_BELOW {
                    true => Density::Comfortable,
                    false => around.get(),
                }));
            }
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
/// bordered surface, each filling it from edge to edge, with a line between those shown.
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
                <Rows rows={children} />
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

/// The rows of a grouped [`Section`], each beneath a line but for the first shown.
#[component]
fn Rows(rows: Children<ListItem>) -> NodeId {
    let first = create_signal(None::<NodeId>);
    let rows = rows
        .map(move |ListItem { node, data }| ListItem {
            node: view! {
                <RuledRow first={first.read_only()}>{node}</RuledRow>
            },
            data,
        })
        .into_run();
    let shown = rows.clone();
    create_binding(move || first.set(shown.items().first().map(|row| row.node)));
    view! {
        <List spacing=Space::None>{Children::from(rows)}</List>
    }
}

#[component]
fn RuledRow(first: ReadSignal<Option<NodeId>>, children: Child) -> NodeId {
    let row = component_node();
    // A row that is not placed yet is told as it becomes the first.
    let beneath = create_memo(move || {
        first
            .get()
            .is_some_and(|first| row.try_get() != Some(first))
    });
    view! {
        <List spacing=Space::None>
            <Show value={beneath}>
                <Frame padding=LINE_PADDING>
                    <Separator />
                </Frame>
            </Show>
            {children}
        </List>
    }
}

/// A title over its description, which leaves no gap in the list around it while it has neither.
#[component]
fn Heading(
    style: TextStyle,
    inset: Padding,
    title: Prop<String>,
    description: Prop<String>,
) -> DynamicSegment<ListItem> {
    let title = create_memo(move || title.get());
    let description = create_memo(move || description.get());
    let titled = create_memo(move || !title.with(String::is_empty));
    let described = create_memo(move || !description.with(String::is_empty));
    view! {
        <Show value={move || titled.get() || described.get()}>
            <Frame padding=inset>
                <List spacing=HEADING_SPACING>
                    <Show value={titled}>
                        <Text style>{title}</Text>
                    </Show>
                    <Show value={described}>
                        <Text style=TextStyle::CAPTION>{description}</Text>
                    </Show>
                </List>
            </Frame>
        </Show>
    }
}
