use be_sdk_beui::be_block_content::{ObjectId, unread};
use be_sdk_beui::beui::icons::{
    Glyph, ICON_CHEVRON_DOWN, ICON_FILE_TEXT, ICON_LINK, ICON_PLUS, ICON_TRIANGLE_ALERT,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, TextAlign, Vec2};
use be_sdk_beui::{SIDE_PANEL_WIDTH, narrow_chrome};
use be_sdk_database::{ChoiceMark, choice_glyph, use_choice_colors};
use be_sdk_ui_database::cell_text;
use be_type_database::database::{CellValue, DatabaseRow, DatabaseValue, short_id};
use be_type_database::database_schema::{DatabaseEnumOption, DatabaseField, DatabaseFieldType};
use beui::Overflow;
use std::rc::Rc;
use uuid::Uuid;

use crate::database_view::root::controls::MARK;
use crate::database_view::root::data::Data;
use crate::database_view::root::header::{Heading, HeadingScrolled};
use crate::database_view::root::row::RowPanel;
use be_sdk_database_view::groups::{Group, GroupKey};
use be_sdk_database_view::sort::BlockLabels;
use beui::drag::Carry;
use beui::{Align, Direction};

const LINE_HEIGHT: f32 = 38.0;
const CODE_WIDTH: f32 = 88.0;
const SPACING: Space = Space::Md;
const PAGE_PART: Uuid = Uuid::nil();
const UNREAD_PART: Uuid = Uuid::max();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Line {
    Header(GroupKey),
    Row(ObjectId),
}

impl Line {
    fn row(self) -> Option<ObjectId> {
        match self {
            Line::Row(row) => Some(row),
            Line::Header(_) => None,
        }
    }
}

/// The row carried out of a list or a board.
#[derive(Clone, Copy)]
pub struct Carried(pub ObjectId);

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Choice(DatabaseEnumOption),
    Link(String),
    Links(String, usize),
    Text(String),
    Page,
    /// Some of the row's fields hold what this version does not read.
    Unread,
}

#[component]
pub fn ListView(data: Data, heading: Memo<Heading>) -> NodeId {
    let groups = visible_groups(data);
    let lines = create_memo(move || {
        let toggled = data.toggled.get();
        groups.with(|groups| {
            let mut lines = Vec::new();
            for group in groups {
                if group.key != GroupKey::All {
                    lines.push(Line::Header(group.key));
                }
                if group.closed != toggled.contains(&group.key) {
                    continue;
                }
                lines.extend(group.rows.iter().copied().map(Line::Row));
            }
            lines
        })
    });
    let empty =
        create_memo(move || groups.with(|groups| groups.iter().all(|group| group.rows.is_empty())));
    let blank = create_memo(
        move || match data.search.with(|search| search.trim().is_empty()) {
            true => "Nothing here yet.".to_owned(),
            false => "No rows match the search.".to_owned(),
        },
    );
    let group_of = move |key: GroupKey| {
        groups.with(|groups| groups.iter().find(|group| group.key == key).cloned())
    };
    let depth = move |line: Line| match line {
        Line::Row(_) => {
            groups.with(|groups| groups.iter().any(|group| group.key != GroupKey::All)) as usize
        }
        Line::Header(_) => 0,
    };
    let item = move |line: Line| match line {
        Line::Row(row) => CollectionItem {
            label: row_name(data, row),
            ..CollectionItem::default()
        },
        Line::Header(key) => {
            let group = group_of(key);
            let closed = group.as_ref().is_some_and(|group| group.closed);
            CollectionItem {
                label: group.map(|group| group.label).unwrap_or_default(),
                heading: true,
                expandable: true,
                expanded: closed == data.toggled.with(|toggled| toggled.contains(&key)),
                ..CollectionItem::default()
            }
        }
    };
    let drops = RowDrops::new(
        move |Carried(row): &Carried| {
            let row = *row;
            move |drop: &RowDrop<Line>| match drop {
                // A group that shows no rows takes them itself.
                RowDrop::Into(Line::Header(key)) => {
                    let shown = lines.with_untracked(|lines| {
                        let at = lines.iter().position(|line| *line == Line::Header(*key));
                        at.is_some_and(|at| matches!(lines.get(at + 1), Some(Line::Row(_))))
                    });
                    !shown && data.moves(row, *key, None)
                }
                RowDrop::Into(Line::Row(_)) => false,
                RowDrop::Among { parent, after } => landing(data, *parent, *after)
                    .is_some_and(|(key, after)| data.moves(row, key, after)),
            }
        },
        move |Carried(row): Carried, drop| {
            let place = match drop {
                RowDrop::Into(line) => landing(data, Some(line), None),
                RowDrop::Among { parent, after } => landing(data, parent, after),
            };
            if let Some((group, after)) = place {
                data.move_row(row, group, after);
            }
        },
    );
    let drag = move |lines: Vec<Line>| {
        let row = lines.first().copied().and_then(Line::row)?;
        data.reorderable.get_untracked().then(|| {
            Carry::new(Carried(row)).preview(move || {
                view! {
                    <CarriedRow data={data} row={row} />
                }
            })
        })
    };
    let toggle = move |line: Line| {
        if let Line::Header(key) = line {
            data.toggle_group(key);
        }
    };
    let collection = ComponentRef::<CollectionApi<Line>>::new();
    view! {
        <Frame fill=ColorRole::Background fill_insets=true>
            <Container>|viewport: ReadSignal<Vec2>| {
                let opened = create_memo(move || data.selected_row());
                create_effect(move || {
                    viewport.track();
                    if let Some(row) = opened.get() {
                        untrack(|| collection.get().reveal(&Line::Row(row)));
                    }
                });
                view! {
                    <Collection
                        api={collection}
                        item={item}
                        current={move || data.selected_row().map(Line::Row)}
                        drag={drag}
                        drops={vec![drops]}
                        on_open={move |CollectionOpen { key: line, .. }: CollectionOpen<Line>| {
                            match line {
                                Line::Row(row) => data.open_row(row),
                                Line::Header(_) => toggle(line),
                            }
                        }}
                    >||
                        <Scroll @test_id={"database-view.list"}>
                            <HeadingScrolled data={data} heading={heading} />
                            <Frame padding={Padding::ZERO.bottom(Space::Xl3)}>
                                <List spacing=Space::None>
                                    <Show value={empty}>
                                        <EmptyState title={blank} />
                                    </Show>
                                    <CollectionGroups
                                        keys={lines}
                                        depth
                                        item_size=LINE_HEIGHT
                                        entry_test_id={|line: Line| match line {
                                            Line::Row(row) => {
                                                format!("database-view.list.row.{}", row.as_uuid())
                                            }
                                            Line::Header(_) => String::new(),
                                        }}
                                        on_expand={move |(line, _): (Line, bool)| toggle(line)}
                                        header={move |handle: CollectionEntryHandle<Line>| {
                                            let key = create_memo(move || match handle.key.get() {
                                                Line::Header(key) => key,
                                                Line::Row(_) => unreachable!("only a header is a heading"),
                                            });
                                            view! {
                                                <GroupHeader
                                                    data={data}
                                                    groups={groups}
                                                    key={key}
                                                />
                                            }
                                        }}
                                    >|handle: CollectionEntryHandle<Line>| {
                                        let row = create_memo(move || match handle.key.get() {
                                            Line::Row(row) => row,
                                            Line::Header(_) => unreachable!("a header is a heading"),
                                        });
                                        view! {
                                            <RowLine data={data} row={row} />
                                        }
                                    }</CollectionGroups>
                                </List>
                            </Frame>
                        </Scroll>
                    </Collection>
                }
            }</Container>
        </Frame>
    }
}

/// The group a place among the lines is in, and the row it is after. Past a group, before the next
/// one's header or past them all, is the end of it.
fn landing(
    data: Data,
    parent: Option<Line>,
    after: Option<Line>,
) -> Option<(GroupKey, Option<ObjectId>)> {
    match (parent, after) {
        (None, Some(Line::Header(key))) => data.groups.with_untracked(|groups| {
            let group = groups.iter().find(|group| group.key == key)?;
            Some((key, group.rows.last().copied()))
        }),
        (None, after) => Some((GroupKey::All, after.and_then(Line::row))),
        (Some(Line::Header(key)), after) => Some((key, after.and_then(Line::row))),
        (Some(Line::Row(_)), _) => None,
    }
}

/// What floats for a row carried off the list.
#[component]
fn CarriedRow(data: Data, row: ObjectId) -> NodeId {
    let name = create_memo(move || row_name(data, row));
    view! {
        <Frame
            width={Size::Custom(SIDE_PANEL_WIDTH)}
            fill=ColorRole::Control
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius=Radius::Row
            padding={Padding::symmetric(Space::Md, Space::Sm)}
        >
            <Text overflow=Overflow::Ellipsis>{name}</Text>
        </Frame>
    }
}

#[component]
pub fn OpenRow(data: Data, row: Memo<Option<ObjectId>>) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Dynamic
                value={row}
                fallback=()
            >|row: ObjectId|
                <ListItem grow=1.0>
                    <RowPanel data={data} row={row} />
                </ListItem>
            </Dynamic>
        </List>
    }
}

pub fn row_name(data: Data, row: ObjectId) -> String {
    row_title(data.row(row).as_deref(), data.title_field.get())
}

pub fn visible_groups(data: Data) -> Memo<Vec<Group>> {
    data.groups
}

#[component]
fn GroupHeader(data: Data, groups: Memo<Vec<Group>>, key: Memo<GroupKey>) -> NodeId {
    let group = create_memo(move || {
        let key = key.get();
        groups.with(|groups| groups.iter().find(|group| group.key == key).cloned())
    });
    let label = create_memo(move || {
        group.with(|group| {
            group
                .as_ref()
                .map(|group| group.label.clone())
                .unwrap_or_default()
        })
    });
    let count = create_memo(move || {
        group
            .with(|group| group.as_ref().map_or(0, |group| group.rows.len()))
            .to_string()
    });
    let option = create_memo(move || {
        group.with(|group| group.as_ref().and_then(|group| group.option.clone()))
    });
    let marked = create_memo(move || {
        option.with(|option| {
            option
                .as_ref()
                .is_some_and(|option| choice_glyph(&option.icon).is_some())
        })
    });
    let collapsed = create_memo(move || {
        let closed = group.with(|group| group.as_ref().is_some_and(|group| group.closed));
        closed != data.toggled.with(|toggled| toggled.contains(&key.get()))
    });
    let toggle = move || data.toggle_group(key.get_untracked());
    let add = move || {
        let mut values = Vec::new();
        let field = data.group_by.get_untracked();
        if let (Some(field), Some(value)) = (
            field,
            group.with_untracked(|group| group.as_ref().and_then(Group::value)),
        ) {
            values.push((field, value));
        }
        if let Some(title) = data.title_field.get_untracked() {
            values.push((title, DatabaseValue::String(String::new()).into()));
        }
        data.new_row(values);
    };
    let read_only = data.table_read_only;
    let named = move |part: &'static str| {
        move || format!("database-view.group.{}.{part}", group_test_key(key.get()))
    };
    view! {
        <Frame fill=ColorRole::Surface padding={Padding::symmetric(Space::Sm, Space::Xs2)}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Button
                    icon_only=true
                    glyph=ICON_CHEVRON_DOWN
                    label={move || match collapsed.get() {
                        true => "Expand".to_owned(),
                        false => "Collapse".to_owned(),
                    }}
                    @test_id={named("toggle")}
                    on_click={toggle}
                />
                <Show value={marked}>
                    <ChoiceMark option={option} size=MARK />
                </Show>
                <ListItem shrink=1.0>
                    <Text overflow=Overflow::Ellipsis>{label}</Text>
                </ListItem>
                <Text style=TextStyle::CAPTION>{count}</Text>
                <ListItem grow=1.0>
                    <Frame />
                </ListItem>
                <Button
                    icon_only=true
                    glyph=ICON_PLUS
                    label="Add a row to this group"
                    disabled={read_only}
                    @test_id={named("add")}
                    on_click={add}
                />
            </List>
        </Frame>
    }
}

pub fn group_test_key(key: GroupKey) -> String {
    match key {
        GroupKey::All => "all".to_owned(),
        GroupKey::Empty => "empty".to_owned(),
        GroupKey::Option(option) => option.to_string(),
        GroupKey::Row(row) => row.row.to_string(),
    }
}

#[component]
fn RowLine(data: Data, row: Memo<ObjectId>) -> NodeId {
    let entry = create_memo(move || data.row(row.get()));
    let code = create_memo(move || short_id(&data.prefix.get(), row.get().as_uuid()));
    let title = create_memo(move || {
        let field = data.title_field.get();
        entry.with(|entry| row_title(entry.as_deref(), field))
    });
    let marks = create_memo(move || {
        data.fields.with(|fields| {
            data.hidden_fields.with(|hidden| {
                fields
                    .iter()
                    .filter(|field| !hidden.contains(&field.id) && iconic(field))
                    .map(|field| field.id)
                    .collect::<Vec<Uuid>>()
            })
        })
    });
    let parts = create_memo(move || {
        let title = data.title_field.get();
        entry.with(|entry| {
            let Some(entry) = entry else {
                return Vec::new();
            };
            data.fields.with(|fields| {
                data.hidden_fields.with(|hidden| {
                    data.labels
                        .with(|labels| row_parts(entry, fields, hidden, labels, title))
                })
            })
        })
    });
    let part_keys = create_memo(move || {
        parts.with(|parts| parts.iter().map(|(key, _)| *key).collect::<Vec<Uuid>>())
    });
    let narrow = narrow_chrome();
    view! {
        <List spacing=Space::None>
            <Show
                value={narrow}
                fallback={move || view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <ListItem min=CODE_WIDTH>
                            <Frame>
                                <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>
                                    {code}
                                </Text>
                            </Frame>
                        </ListItem>
                        <Marks data={data} entry={entry} marks={marks} />
                        <ListItem grow=1.0 shrink=1.0>
                            <Text overflow=Overflow::Ellipsis>{title}</Text>
                        </ListItem>
                        <Parts parts={parts} keys={part_keys} />
                    </List>
                }}
            >
                <List spacing=Space::None>
                    <List direction=Direction::Horizontal align=Align::Start spacing=SPACING>
                        <Marks data={data} entry={entry} marks={marks} />
                        <ListItem grow=1.0>
                            <Text>{title}</Text>
                        </ListItem>
                    </List>
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=Space::Md
                        wrap=true
                    >
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{code}</Text>
                        <Parts parts={parts} keys={part_keys} />
                    </List>
                </List>
            </Show>
        </List>
    }
}

#[component]
fn Marks(data: Data, entry: Memo<Option<Rc<DatabaseRow>>>, marks: Memo<Vec<Uuid>>) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
            <ForEach value={marks}>|field: Uuid| {
                let option = create_memo(move || {
                    let chosen = entry.with(|entry| match entry.as_ref()?.value(field) {
                        Some(DatabaseValue::Enum(option)) => Some(*option),
                        _ => None,
                    })?;
                    data.fields.with(|fields| {
                        fields
                            .iter()
                            .find(|known| known.id == field)
                            .and_then(|known| known.option(chosen).cloned())
                    })
                });
                let set = create_memo(move || option.with(Option::is_some));
                let side = use_icon_size(MARK);
                view! {
                    <Frame width=side height=side>
                        <Show
                            value={set}
                            fallback={|| view! {
                                <Frame />
                            }}
                        >
                            <ChoiceMark option={option} size=MARK />
                        </Show>
                    </Frame>
                }
            }</ForEach>
        </List>
    }
}

#[component]
pub fn Parts(
    parts: Memo<Vec<(Uuid, Part)>>,
    keys: Memo<Vec<Uuid>>,
    #[prop(default = false)] wrap: bool,
) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm wrap={wrap}>
            <ForEach value={keys}>|key: Uuid| {
                let part = create_memo(move || {
                    parts.with(|parts| {
                        parts.iter().find(|(held, _)| *held == key).map(|(_, part)| part.clone())
                    })
                });
                view! {
                    <RowPart part={part} />
                }
            }</ForEach>
        </List>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartKind {
    Mark(Glyph),
    Plain,
    Chip,
}

#[component]
fn RowPart(part: Memo<Option<Part>>) -> NodeId {
    let text = create_memo(move || {
        part.with(|part| match part {
            Some(Part::Choice(option)) => option.name.clone(),
            Some(Part::Link(label)) | Some(Part::Text(label)) => label.clone(),
            Some(Part::Links(name, count)) => format!("{name} {count}"),
            Some(Part::Page | Part::Unread) | None => String::new(),
        })
    });
    let kind = create_memo(move || {
        part.with(|part| match part {
            Some(Part::Page) | None => PartKind::Mark(ICON_FILE_TEXT),
            Some(Part::Unread) => PartKind::Mark(ICON_TRIANGLE_ALERT),
            Some(Part::Text(_)) => PartKind::Plain,
            Some(Part::Choice(_) | Part::Link(_) | Part::Links(..)) => PartKind::Chip,
        })
    });
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Dynamic value={kind}>|kind: PartKind| {
                match kind {
                    PartKind::Mark(glyph) => view! {
                        <Text size=MARK color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph />
                        </Text>
                    },
                    PartKind::Plain => view! {
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{text}</Text>
                    },
                    PartKind::Chip => view! {
                        <Chip part={part} text={text} />
                    },
                }
            }</Dynamic>
        </List>
    }
}

#[component]
fn Chip(part: Memo<Option<Part>>, text: Memo<String>) -> NodeId {
    let colors = use_choice_colors();
    let choice = create_memo(move || match part.get() {
        Some(Part::Choice(option)) => Some(option),
        _ => None,
    });
    let dotted = create_memo(move || choice.with(Option::is_some));
    let dot = move || match choice.get() {
        Some(option) => ColorRole::Custom(colors.get(&option.color)),
        None => ColorRole::TextMuted,
    };
    let linked = create_memo(move || part.with(|part| matches!(part, Some(Part::Links(..)))));
    view! {
        <Frame
            border={Border::DEFAULT}
            radius=Radius::Row
            padding={Padding::symmetric(Space::Md, Space::Xs2)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                <Show value={dotted}>
                    <Frame
                        width={Size::Custom(8.0)}
                        height={Size::Custom(8.0)}
                        radius=Radius::Full
                        fill={dot}
                    />
                </Show>
                <Show value={linked}>
                    <Text size=TextSize::Small color=TextColor::Muted align=TextAlign::Center>
                        <Icon glyph=ICON_LINK />
                    </Text>
                </Show>
                <Text style=TextStyle::CAPTION align=TextAlign::Start>{text}</Text>
            </List>
        </Frame>
    }
}

pub fn iconic(field: &DatabaseField) -> bool {
    field.field_type == DatabaseFieldType::Enum
        && field
            .enum_options
            .iter()
            .any(|option| choice_glyph(&option.icon).is_some())
}

pub fn row_title(entry: Option<&DatabaseRow>, field: Option<Uuid>) -> String {
    let text = field
        .zip(entry)
        .and_then(|(field, entry)| match entry.value(field) {
            Some(DatabaseValue::String(text)) if !text.trim().is_empty() => Some(text.clone()),
            Some(_) => None,
            None => entry
                .misread(field)
                .map(|misread| unread(misread).to_owned()),
        });
    text.unwrap_or_else(|| "Untitled".to_owned())
}

pub fn row_parts(
    entry: &DatabaseRow,
    fields: &[DatabaseField],
    hidden: &[Uuid],
    labels: &BlockLabels,
    title: Option<Uuid>,
) -> Vec<(Uuid, Part)> {
    let mut parts: Vec<(Uuid, Part)> = fields
        .iter()
        .filter(|field| Some(field.id) != title && !hidden.contains(&field.id) && !iconic(field))
        .filter_map(|field| {
            let part = match (field.field_type, entry.cell(field)?) {
                (_, CellValue::Links(links)) if field.relation_options.multiple => {
                    Part::Links(field.name.clone(), links.len())
                }
                (_, CellValue::Links(links)) => Part::Link(labels.row(links.first()?)),
                (DatabaseFieldType::Enum, CellValue::Value(DatabaseValue::Enum(option))) => {
                    match field.option(option) {
                        Some(option) => Part::Choice(option.clone()),
                        None => Part::Text(cell_text(entry, field, labels)),
                    }
                }
                (DatabaseFieldType::Boolean, CellValue::Value(DatabaseValue::Boolean(on))) => {
                    if !on {
                        return None;
                    }
                    Part::Text(field.name.clone())
                }
                _ => {
                    let text = cell_text(entry, field, labels);
                    if text.trim().is_empty() {
                        return None;
                    }
                    Part::Text(text)
                }
            };
            Some((field.id, part))
        })
        .collect();
    if fields.iter().any(|field| entry.misread(field.id).is_some()) {
        parts.push((UNREAD_PART, Part::Unread));
    }
    if entry.page().is_some() {
        parts.push((PAGE_PART, Part::Page));
    }
    parts
}
