use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{ICON_CHEVRONS_UP_DOWN, ICON_PLUS};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_database::ChoiceMark;
use be_type_database::database::{DatabaseValue, short_id};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use uuid::Uuid;

use crate::database_view::groups::{Group, GroupKey};
use crate::database_view::root::controls::MARK;
use crate::database_view::root::data::Data;
use crate::database_view::root::list::{
    Parts, Rows, group_test_key, row_name, row_parts, row_title,
};
use beui::drag::Carry;
use beui::{Align, Direction};

const COLUMN_WIDTH: f32 = 272.0;
const FOLDED_WIDTH: Size = Size::Xl2;
const COLUMN_SPACING: Space = Space::Lg;
const CARD_SPACING: Space = Space::Md;
const PADDING: Space = Space::Lg;
const CARD_HEIGHT: f32 = 104.0;

#[component]
pub fn Kanban(data: Data) -> NodeId {
    let status = status_field(data);
    let ready = create_memo(move || status.get().is_some());
    let columns = create_memo(move || {
        data.groups.with(|groups| {
            groups
                .iter()
                .map(|group| group.key)
                .collect::<Vec<GroupKey>>()
        })
    });
    view! {
        <Frame fill=ColorRole::Background>
            <List spacing=Space::None>
                <Show
                    value={ready}
                    fallback={|| view! {
                        <Frame padding=PADDING>
                            <Text style=TextStyle::CAPTION>
                                "Choose the choice field whose options make the columns, under Display."
                            </Text>
                        </Frame>
                    }}
                >
                    <ListItem grow=1.0>
                        <Scroll direction=Direction::Horizontal>
                            <Frame padding=PADDING>
                                <List direction=Direction::Horizontal spacing=COLUMN_SPACING>
                                    <ForEach value={columns}>|key: GroupKey|
                                        <Column data={data} key={key} />
                                    </ForEach>
                                </List>
                            </Frame>
                        </Scroll>
                    </ListItem>
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn Column(data: Data, key: GroupKey) -> NodeId {
    let group = create_memo(move || {
        data.groups
            .with(|groups| groups.iter().find(|group| group.key == key).cloned())
    });
    let folded = create_memo(move || {
        let closed = group.with(|group| group.as_ref().is_some_and(|group| group.closed));
        closed != data.toggled.with(|toggled| toggled.contains(&key))
    });
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Show
                value={folded}
                fallback={move || view! {
                    <OpenColumn data={data} group={group} key={key} />
                }}
            >
                <FoldedColumn data={data} group={group} key={key} />
            </Show>
        </List>
    }
}

#[component]
fn FoldedColumn(data: Data, group: Memo<Option<Group>>, key: GroupKey) -> NodeId {
    let option = create_memo(move || {
        group.with(|group| group.as_ref().and_then(|group| group.option.clone()))
    });
    let count = create_memo(move || {
        group
            .with(|group| group.as_ref().map_or(0, |group| group.rows.len()))
            .to_string()
    });
    let name = create_memo(move || {
        group.with(|group| {
            group
                .as_ref()
                .map(|group| format!("Show {}", group.label))
                .unwrap_or_default()
        })
    });
    let unfold = move || data.toggle_group(key);
    view! {
        <Frame
            width=FOLDED_WIDTH
            fill=ColorRole::Surface
            radius=Radius::Lg
            padding={Padding::vertical(Space::Md)}
        >
            <List align=Align::Center spacing=Space::Md>
                <ChoiceMark option={option} size=MARK />
                <Text style=TextStyle::CAPTION>{count}</Text>
                <Button
                    icon_only=true
                    glyph=ICON_CHEVRONS_UP_DOWN
                    label={name}
                    variant=ButtonVariant::Ghost
                    size=ButtonSize::Small
                    @test_id={format!("database-view.kanban.unfold.{}", group_test_key(key))}
                    on_click={unfold}
                />
            </List>
        </Frame>
    }
}

#[component]
fn OpenColumn(data: Data, group: Memo<Option<Group>>, key: GroupKey) -> NodeId {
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
    let keys = create_memo(move || {
        group.with(|group| {
            group
                .as_ref()
                .map(|group| group.rows.clone())
                .unwrap_or_default()
        })
    });
    let value = create_memo(move || group.with(|group| group.as_ref().and_then(Group::value)));
    let add = move || {
        let Some(field_id) = data.group_by.get_untracked() else {
            return;
        };
        let mut values = Vec::new();
        if let Some(value) = value.get_untracked() {
            values.push((field_id, value));
        }
        if let Some(title) = data.title_field.get_untracked() {
            values.push((title, DatabaseValue::String(String::new())));
        }
        data.new_row(values);
    };
    let read_only = data.read_only;
    let test_key = match key {
        GroupKey::Option(option) => option.to_string(),
        _ => "none".to_owned(),
    };
    let column_id = format!("database-view.kanban.column.{test_key}");
    let add_id = format!("database-view.kanban.add.{test_key}");
    let is_sorted = move || data.sort.with_untracked(Option::is_some);
    let commit = move |Rows(moved): Rows, drop| {
        if let RowDrop::Among { after, .. } = drop {
            data.move_rows(&moved, key, after);
        }
    };
    let among = |after: Option<ObjectId>| RowDrop::Among {
        parent: None,
        after,
    };
    let unsorted = RowDrops::new(
        move |Rows(moved): &Rows| {
            let moved = moved.clone();
            move |drop: &RowDrop<ObjectId>| match drop {
                RowDrop::Among { after, .. } if !is_sorted() => data.moves(&moved, key, *after),
                _ => false,
            }
        },
        commit,
    );
    // A sorted column puts a card where the sort has it, and does nothing with one of its own.
    let sorted = RowDrops::sorted(
        move |Rows(moved): &Rows| {
            let first = *moved.first().filter(|_| is_sorted())?;
            keys.with_untracked(|keys| {
                if keys.contains(&first) {
                    return None;
                }
                let slot = data.slot_in(first, key)?.min(keys.len());
                Some(among(slot.checked_sub(1).map(|at| keys[at])))
            })
        },
        commit,
    );
    let drag = move |rows: Vec<ObjectId>| {
        let first = *rows.first()?;
        (!data.read_only.get_untracked()).then(|| {
            Carry::new(Rows(rows)).preview(move || {
                view! {
                    <Frame
                        width={Size::Custom(COLUMN_WIDTH - 16.0)}
                        @test_id="database-view.card-ghost"
                    >
                        <CardFace data={data} row={first} />
                    </Frame>
                }
            })
        })
    };
    let collection = ComponentRef::<CollectionApi<ObjectId>>::new();
    view! {
        <Collection
            api={collection}
            item={move |row: ObjectId| CollectionItem {
                label: row_name(data, row),
                ..CollectionItem::default()
            }}
            current={move || data.selected_row().filter(|row| keys.with(|keys| keys.contains(row)))}
            drag={drag}
            drops={vec![unsorted, sorted]}
            on_open={move |CollectionOpen { key: row, .. }: CollectionOpen<ObjectId>| {
                if let Some(index) = data.index_of(row) {
                    data.select(index, None);
                }
            }}
        >||
            <Frame
                width={Size::Custom(COLUMN_WIDTH)}
                fill=ColorRole::Surface
                border={move || {
                    let visited = collection.get().visited();
                    visited.then_some(Border::new(ColorRole::Accent).width(Stroke::Focus))
                }}
                radius=Radius::Lg
                padding={Padding::horizontal(Space::Md).bottom(Space::Md)}
                @test_id={column_id}
            >
                <List spacing=CARD_SPACING>
                    <Frame padding={Padding::vertical(Space::Xs).left(Space::Xs)}>
                        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                            <ChoiceMark option={option} size=MARK />
                            <Text>{label}</Text>
                            <Text style=TextStyle::CAPTION>{count}</Text>
                            <ListItem grow=1.0>
                                <Frame />
                            </ListItem>
                            <Button
                                icon_only=true
                                glyph=ICON_PLUS
                                label="Add card"
                                variant=ButtonVariant::Ghost
                                size=ButtonSize::Small
                                disabled={read_only}
                                @test_id={add_id}
                                on_click={add}
                            />
                        </List>
                    </Frame>
                    <ListItem grow=1.0>
                        <Scroll>
                            <CollectionList
                                keys
                                spacing=CARD_SPACING
                                item_size=CARD_HEIGHT
                                entry_test_id={|row: ObjectId| {
                                    format!("database-view.card.{}", row.as_uuid())
                                }}
                            >|handle: CollectionEntryHandle<ObjectId>| {
                                let lines = format!("database-view.card.{}.lines", handle.key.as_uuid());
                                view! {
                                    <CardLines data={data} row={handle.key} @test_id={lines} />
                                }
                            }</CollectionList>
                        </Scroll>
                    </ListItem>
                </List>
            </Frame>
        </Collection>
    }
}

#[component]
fn CardFace(data: Data, row: ObjectId) -> NodeId {
    view! {
        <Frame
            fill=ColorRole::Control
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius={Radius::Tab}
            padding={Padding::symmetric(Space::Md, Space::Md)}
        >
            <CardLines data={data} row={row} />
        </Frame>
    }
}

#[component]
fn CardLines(data: Data, row: ObjectId) -> NodeId {
    let entry = create_memo(move || {
        let index = data.row_index.with(|indices| indices.get(&row).copied())?;
        data.rows.with(|rows| rows.get(index).cloned())
    });
    let code = create_memo(move || short_id(&data.prefix.get(), row.as_uuid()));
    let title = create_memo(move || {
        let field = data.title_field.get();
        entry.with(|entry| row_title(entry.as_deref(), field))
    });
    let parts = create_memo(move || {
        let title = data.title_field.get();
        let column = data.group_by.get();
        entry.with(|entry| {
            let Some(entry) = entry else {
                return Vec::new();
            };
            data.fields.with(|fields| {
                data.hidden_fields.with(|hidden| {
                    let mut hidden = hidden.clone();
                    hidden.extend(column);
                    data.labels
                        .with(|labels| row_parts(entry, fields, &hidden, labels, title))
                })
            })
        })
    });
    let keys = create_memo(move || {
        parts.with(|parts| parts.iter().map(|(key, _)| *key).collect::<Vec<Uuid>>())
    });
    view! {
        <List spacing=Space::Sm>
            <Text style=TextStyle::CAPTION>{code}</Text>
            <Text>{title}</Text>
            <Parts parts={parts} keys={keys} wrap=true />
        </List>
    }
}

pub fn status_field(data: Data) -> Memo<Option<DatabaseField>> {
    let fields = data.fields;
    let chosen = data.group_by;
    create_memo(move || {
        let chosen = chosen.get()?;
        fields.with(|fields| {
            fields
                .iter()
                .find(|field| field.id == chosen && field.field_type == DatabaseFieldType::Enum)
                .cloned()
        })
    })
}
