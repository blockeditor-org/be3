use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Extent};

use crate::back_slide::Ground;
use crate::border::Separator;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::scroll::Scroll;
use crate::text::{Text, TextColor, TextStyle};
use crate::tokens::{Padding, Space};

const WIDTH: f32 = 680.0;
const NARROW_WIDTH: f32 = 420.0;
const INSET: Space = Space::Xl3;
const SMALL_INSET: Space = Space::Lg;
const SMALL_BELOW: f32 = 480.0;
const SMALL_PADDING_VERTICAL: Space = Space::Xl2;
const PAGE_SPACING: Space = Space::Xl2;
const SECTION_SPACING: Space = Space::Md;
const CONTENT_SPACING: Space = Space::Lg;
const HEADING_SPACING: Space = Space::Sm;
const GROUPED_HEADING_INSET: Padding = Padding::horizontal(Space::Xs);
const LINE_PADDING: Padding = Padding::horizontal(Space::Xl);

/// A page of an app: its title and description over its sections, inset from the edges, no
/// wider than reads well and scrolling as a whole. A `ListItem sticky=Sticky::Start` in it, filled so what
/// passes under it is hidden, stays in view above a long list. `narrow` is for a page that asks
/// one thing, such as signing in or choosing an account. What is inside asks the page's width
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
                true => Padding::symmetric(SMALL_INSET, SMALL_PADDING_VERTICAL),
                false => Padding::all(INSET),
            });
            view! {
                <Scroll>
                    <Frame padding align={Align2::new(Align::Center, Align::Start)}>
                        <Frame width={Extent::at_most(content)}>
                            <unstyled::Container>|_size|
                                <List spacing=PAGE_SPACING>
                                    <Heading
                                        style=TextStyle::PAGE
                                        inset=Padding::ZERO
                                        title
                                        description
                                        about={TextStyle::BODY.color(TextColor::Muted)}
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
    #[prop(children)] content: Build<Children<ListItem>>,
) -> NodeId {
    let inset = match grouped {
        true => GROUPED_HEADING_INSET,
        false => Padding::ZERO,
    };
    let content = match grouped {
        true => view! {
            <Group>{content.call()}</Group>
        },
        false => view! {
            <List spacing=CONTENT_SPACING>{content.call()}</List>
        },
    };
    view! {
        <List spacing=SECTION_SPACING>
            <Heading style=TextStyle::SECTION inset title description about=TextStyle::CAPTION />
            {content}
        </List>
    }
}

/// What a grouped [`Section`] holds, on a fill of its own.
#[component]
fn Group(#[prop(children)] content: Build<Children<ListItem>>) -> NodeId {
    Ground::Filled(ColorRole::Surface).provide();
    view! {
        <Frame fill=ColorRole::Surface border={Border::DEFAULT} radius=Radius::Card>
            <Rows rows={content.call()} />
        </Frame>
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
    about: TextStyle,
) -> DynamicSegment<ListItem> {
    let title = title.memo();
    let description = description.memo();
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
                        <Text style=about>{description}</Text>
                    </Show>
                </List>
            </Frame>
        </Show>
    }
}
