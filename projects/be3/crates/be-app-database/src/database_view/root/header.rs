use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{ICON_PLUS, ICON_SEARCH, ICON_SLIDERS_HORIZONTAL};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{LiveExt, narrow_chrome};
use be_type_database::database::DatabaseValue;
use uuid::Uuid;

use crate::database_view::root::data::Data;
use crate::database_view::root::display::{ChangedByNewer, DisplayOptions};
use crate::database_view::root::filters::{FilterBar, FilterList};
use beui::{Align, Direction};

const GUTTER: Space = Space::Lg;
const SPACING: Space = Space::Md;
const SEARCH_WIDTH: f32 = 220.0;
const DISPLAY_WIDTH: Size = Size::Custom(380.0);
const WIDE_WIDTH: f32 = 560.0;

/// Where the heading, the tabs and the search of a database are.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Heading {
    /// Nowhere: in a preview.
    #[default]
    None,
    /// Above the rows, standing still.
    Above,
    /// First in what scrolls the rows, and scrolled away with them: in a narrow window.
    Scrolled,
}

/// Where the heading of an editor goes. A pane beside the rows, which makes their place narrow in a
/// wide window, leaves it where it is: what scrolls is built anew as that changes.
pub fn heading() -> Memo<Heading> {
    let narrow = narrow_chrome();
    create_memo(move || match narrow.get() {
        true => Heading::Scrolled,
        false => Heading::Above,
    })
}

/// The heading that stands above the rows.
#[component]
pub fn HeadingAbove(data: Data) -> NodeId {
    view! {
        <Container>|_| {
            let squeezed = narrower_than(WIDE_WIDTH);
            view! {
                <List spacing=Space::None>
                    <Show
                        value={squeezed}
                        fallback={move || view! {
                            <WideHeader data={data} />
                        }}
                    >
                        <NarrowHeader data={data} />
                    </Show>
                </List>
            }
        }</Container>
    }
}

/// The heading that scrolls away with the rows, where that is its place: every kind of view puts it
/// first in what scrolls its rows.
#[component]
pub fn HeadingScrolled(data: Data, heading: Memo<Heading>) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Show value={move || heading.get() == Heading::Scrolled}>
                <NarrowHeader data={data} />
            </Show>
        </List>
    }
}

/// `children`, whose parts scroll apart from one another where the heading stands still. Where it
/// scrolls away all of it is one scroll with it, as long as its rows are, and its parts are not
/// scrolled by themselves (`Part`).
#[component]
pub fn Whole(
    data: Data,
    heading: Memo<Heading>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    let again = content.clone();
    view! {
        <List spacing=Space::None>
            <Show
                value={move || heading.get() == Heading::Scrolled}
                fallback={move || view! {
                    <ListItem grow=1.0>{content.call()}</ListItem>
                }}
            >
                <ListItem grow=1.0>
                    <Scroll>
                        <HeadingScrolled data={data} heading={heading} />
                        <ListItem grow=1.0>{again.call()}</ListItem>
                    </Scroll>
                </ListItem>
            </Show>
        </List>
    }
}

/// A part of a `Whole`: a scroll of its own, but where the whole of it is one.
#[component]
pub fn Part(heading: Memo<Heading>, #[prop(children)] content: BuildFn<NodeId>) -> NodeId {
    match heading.get_untracked() {
        Heading::Scrolled => content.call(),
        Heading::None | Heading::Above => view! {
            <Scroll>
                <ListItem grow=1.0>{content.call()}</ListItem>
            </Scroll>
        },
    }
}

#[component]
fn WideHeader(data: Data) -> NodeId {
    let count = row_count(data);
    view! {
        <Frame padding={Padding::horizontal(GUTTER).top(Space::Md).bottom(Space::Sm)}>
            <List spacing=Space::Sm>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <Text style=TextStyle::HEADING>{data.name}</Text>
                    <ListItem grow=1.0 shrink=1.0>
                        <Scroll direction=Direction::Horizontal>
                            <ViewTabs data={data} />
                        </Scroll>
                    </ListItem>
                    <ListItem length=SEARCH_WIDTH>
                        <ViewSearch data={data} />
                    </ListItem>
                    <NewRow data={data} compact=false />
                </List>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0 shrink=1.0>
                        <FilterBar data={data} />
                    </ListItem>
                    <Text style=TextStyle::CAPTION>{count}</Text>
                    <Button
                        label="Display"
                        glyph=ICON_SLIDERS_HORIZONTAL
                        popover_width=DISPLAY_WIDTH
                        @test_id={"database-view.display"}
                    >|popup: PopupHandle|
                        <List spacing=Space::Lg>
                            <Show value={data.view_locked}>
                                <ChangedByNewer />
                            </Show>
                            <DisplayOptions data={data} close={popup.close} />
                        </List>
                    </Button>
                </List>
            </List>
        </Frame>
    }
}

#[component]
fn NarrowHeader(data: Data) -> NodeId {
    let sheet = create_signal(false);
    let filtered = create_memo(move || match data.filter_items.with(Vec::len) {
        0 => "Filter and display".to_owned(),
        count => format!("Filter and display · {count}"),
    });
    let count = row_count(data);
    let open = move || sheet.set(true);
    let close = move || sheet.set(false);
    let opener = NodeRef::new();
    view! {
        <Frame padding={Padding::symmetric(GUTTER, Space::Md)}>
            <List spacing=SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0>
                        <Text style=TextStyle::HEADING>{data.name}</Text>
                    </ListItem>
                    <Text style=TextStyle::CAPTION>{count}</Text>
                    <NewRow data={data} compact=true />
                </List>
                <Scroll direction=Direction::Horizontal>
                    <ViewTabs data={data} />
                </Scroll>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0>
                        <ViewSearch data={data} />
                    </ListItem>
                    <Button
                        label={filtered}
                        glyph=ICON_SLIDERS_HORIZONTAL
                        @node_ref={&opener}
                        @test_id={"database-view.filter-and-display"}
                        on_click={open}
                    />
                </List>
                <Dialog
                    open={sheet}
                    title="Filter and display"
                    anchor={DialogAnchor::Control(opener)}
                    id="database-view.sheet"
                    on_dismiss={close}
                >
                    <Show value={data.view_locked}>
                        <ChangedByNewer />
                    </Show>
                    <Section title="Filters">
                        <FilterList data={data} />
                    </Section>
                    <DisplayOptions data={data} close={close} />
                </Dialog>
            </List>
        </Frame>
    }
}

fn row_count(data: Data) -> be_sdk_beui::beui::reactive::Memo<String> {
    let groups = data.groups;
    create_memo(move || {
        let count: usize = groups.with(|groups| groups.iter().map(|group| group.rows.len()).sum());
        match count {
            1 => "1 row".to_owned(),
            count => format!("{count} rows"),
        }
    })
}

#[component]
fn ViewTabs(data: Data) -> NodeId {
    let keys = create_memo(move || {
        data.views
            .with(|views| views.iter().map(|(id, _)| *id).collect::<Vec<Uuid>>())
    });
    // Never the one pressed, which opens beside or in place of this one.
    let shown = create_memo(move || data.editor().block_id());
    let create = move || data.new_view();
    let read_only = create_memo(move || !data.editor().editable().get());
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
            <SegmentedControl
                label="Views"
                opens=true
                options={view! {
                    <ForEach value={keys}>|view: Uuid| {
                        let name = create_memo(move || {
                            data.views.with(|views| {
                                views.iter().find(|(id, _)| *id == view).map(|(_, name)| name.clone()).unwrap_or_default()
                            })
                        });
                        view! {
                            <ChoiceItem
                                value=view
                                label={name}
                                @test_id={format!("database-view.view.{view}")}
                            />
                        }
                    }</ForEach>
                }}
                selected={Binding::new(shown, move |view: Uuid| data.open_view(view))}
            />
            <Toolbar>||
                <Button
                    icon_only=true
                    glyph=ICON_PLUS
                    label="New view"
                    disabled={read_only}
                    @test_id={"database-view.views.new"}
                    on_click={create}
                />
            </Toolbar>
        </List>
    }
}

#[component]
fn ViewSearch(data: Data) -> NodeId {
    let query = data.search;
    let typed = move |text: String| data.set_search(text);
    view! {
        <TextInput
            value={Binding::new(query, typed)}
            placeholder="Search"
            glyph=ICON_SEARCH
            clearable=true
            @test_id={"database-view.search"}
        />
    }
}

#[component]
fn NewRow(data: Data, compact: bool) -> NodeId {
    let add = move || {
        let mut values = Vec::new();
        if let Some(title) = data.title_field.get_untracked() {
            values.push((title, DatabaseValue::String(String::new()).into()));
        }
        data.new_row(values);
    };
    let disabled = move || data.table_read_only.get() || data.title_field.get().is_none();
    match compact {
        true => view! {
            <Button
                icon_only=true
                glyph=ICON_PLUS
                label="New"
                role=ButtonRole::Primary
                disabled={disabled}
                @test_id={"database-view.new"}
                on_click={add}
            />
        },
        false => view! {
            <Button
                label="New"
                glyph=ICON_PLUS
                role=ButtonRole::Primary
                disabled={disabled}
                @test_id={"database-view.new"}
                on_click={add}
            />
        },
    }
}
