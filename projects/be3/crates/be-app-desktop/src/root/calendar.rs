use be_wasm_schema::Schema;
use std::collections::BTreeMap;

use be_sdk_beui::be_block_content::Root;
use be_sdk_beui::be_block_content::{ViewRef, ViewStateKind};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::datetime::{Date, HourCycle, SECONDS_PER_DAY, Time};
use be_sdk_beui::beui::icons::ICON_CALENDAR_DAYS;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::calendar::use_calendar_width;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    BlockParent, BlockQuery, Editor, EditorExt, LiveExt, NewBlock, RelatedContent, utc_offset,
};
use be_sdk_shell::Workspace;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue};
use be_type_database::database_schema::{DatabaseFieldType, DatabaseSchema, DatabaseSchemaContent};
use be_type_database::database_view::{
    ColumnRef, DatabaseView, DatabaseViewContent, DatabaseViewKind,
};
use beui::{Align, Direction};
use uuid::Uuid;

/// The desktop's calendar, a child block the clock shows.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
pub(crate) struct KeptCalendar(pub(crate) ViewRef);

impl ViewStateKind for KeptCalendar {
    const ID: Uuid = Uuid::from_u128(0x6465_736b_746f_702d_6361_6c65_6e64_0001);
}
const SPACING: Space = Space::Md;
const EVENT_SPACING: Space = Space::Xs2;
const UNTITLED: &str = "Untitled";
const TIME_WIDTH: Size = Size::Xl;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DayEvent {
    starts: i64,
    title: String,
}

fn today() -> Date {
    let unix = i64::try_from(be_sdk_beui::wall_clock().as_secs()).unwrap_or(0);
    Date::from_days((unix + i64::from(utc_offset())).div_euclid(SECONDS_PER_DAY))
}

#[component]
pub(crate) fn DesktopCalendar(workspace: Workspace, popover: PopupHandle) -> NodeId {
    let editor = workspace.editor();
    let block = calendar_block(editor);
    let today = create_memo(today);
    let picked = create_signal(Some(today.get_untracked()));
    let day = create_memo(move || picked.get().unwrap_or_else(|| today.get()));
    let heading = create_memo(move || match day.get() == today.get() {
        true => "Today".to_owned(),
        false => {
            let day = day.get();
            format!("{} {} {}", day.weekday().name(), day.day, day.month_name())
        }
    });
    let events = day_events(editor, block, day);
    let none = create_memo(move || events.with(Vec::is_empty));
    let open = move || {
        if let Some(block) = block.get_untracked() {
            workspace.open_block(block, DatabaseView::CONTENT_TYPE);
            popover.close.call(());
        }
    };
    let width = use_calendar_width();
    view! {
        <Frame width={move || Length::AtMost(width.get())}>
            <List spacing=SPACING @test_id={"desktop.calendar"}>
                <Calendar
                    selected={picked}
                    today={move || Some(today.get())}
                    width={Length::FILL}
                />
                <List spacing=EVENT_SPACING @test_id={"desktop.calendar.events"}>
                    <Text weight=Weight::Bold>{heading}</Text>
                    <Show
                        value={none}
                        fallback={move || view! {
                            <ForEach value={events}>|event: DayEvent|
                                <EventRow event />
                            </ForEach>
                        }}
                    >
                        <EmptyState title="No events" />
                    </Show>
                </List>
                <Button
                    label="Open calendar"
                    glyph=ICON_CALENDAR_DAYS
                    disabled={move || block.with(Option::is_none)}
                    @test_id={"desktop.calendar.open"}
                    on_click={open}
                />
            </List>
        </Frame>
    }
}

#[component]
fn EventRow(event: DayEvent) -> NodeId {
    let minutes = event.starts.rem_euclid(SECONDS_PER_DAY) / 60;
    let at = Time::from_minutes(u32::try_from(minutes).unwrap_or(0)).format(HourCycle::H24);
    view! {
        <List direction=Direction::Horizontal align=Align::Baseline spacing=SPACING>
            <Frame width={use_text_room(TIME_WIDTH)}>
                <Text style=TextStyle::CAPTION>{at}</Text>
            </Frame>
            <ListItem shrink=1.0>
                <Text>{event.title}</Text>
            </ListItem>
        </List>
    }
}

fn day_events(editor: Editor, block: Memo<Option<Uuid>>, day: Memo<Date>) -> Memo<Vec<DayEvent>> {
    let view = RelatedContent::<DatabaseViewContent>::following(editor, block);
    let found = view.project(|view| {
        let view = view.root();
        (
            view.database.map(Uuid::from),
            view.calendar_start.map(ColumnRef::id),
        )
    });
    let database_id = create_memo(move || found.get().0);
    let start = create_memo(move || found.get().1);
    let database = RelatedContent::<DatabaseContent>::following(editor, database_id);
    let schema = database.project(|database| database.root().schema.map(Uuid::from));
    let schema_id = create_memo(move || schema.get());
    let schema = RelatedContent::<DatabaseSchemaContent>::following(editor, schema_id);
    let title = schema.project(|schema| schema.root().title_field());
    let rows = database.project(|database| {
        database
            .root()
            .rows
            .iter()
            .map(|row| row.values().clone())
            .collect::<Vec<BTreeMap<Uuid, DatabaseValue>>>()
    });
    create_memo(move || {
        let Some(start) = start.get() else {
            return Vec::new();
        };
        let title = title.get();
        let first = day.get().days() * SECONDS_PER_DAY;
        let day = first..first + SECONDS_PER_DAY;
        let mut events: Vec<DayEvent> = rows.with(|rows| {
            rows.iter()
                .filter_map(|values| {
                    let Some(DatabaseValue::Datetime(starts)) = values.get(&start) else {
                        return None;
                    };
                    let title = title
                        .and_then(|title| match values.get(&title) {
                            Some(DatabaseValue::String(text)) if !text.trim().is_empty() => {
                                Some(text.clone())
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| UNTITLED.to_owned());
                    day.contains(starts).then_some(DayEvent {
                        starts: *starts,
                        title,
                    })
                })
                .collect()
        });
        events.sort_by(|left, right| {
            left.starts
                .cmp(&right.starts)
                .then_with(|| left.title.cmp(&right.title))
        });
        events.dedup();
        events
    })
}

fn calendar_block(editor: Editor) -> Memo<Option<Uuid>> {
    let kept = editor.view_state::<KeptCalendar>();
    let stored = create_memo(move || {
        kept.get()
            .ok()
            .flatten()
            .and_then(|calendar| calendar.0.block())
    });
    let children = editor
        .blocks(BlockQuery::Children(editor.block_id()))
        .signal();
    let created = create_signal(None::<Uuid>);
    let held = create_memo(move || {
        stored.get().filter(|id| {
            created.get() == Some(*id)
                || children.with(|children| {
                    children.as_ref().map_or(true, |children| {
                        children.iter().any(|child| child.id == *id)
                    })
                })
        })
    });
    let editable = editor.editable().signal();
    create_effect(move || {
        let ready = editor.view_block().is_some() && !matches!(kept.get(), Err(Pending::Loading));
        if !ready || !editable.get() || held.get().is_some() {
            return;
        }
        untrack(|| {
            let calendar = create_calendar(editor);
            created.set(Some(calendar));
            kept.set(Some(KeptCalendar(ViewRef::new(calendar))));
        });
    });
    held
}

fn create_calendar(editor: Editor) -> Uuid {
    let mut schema = DatabaseSchemaContent::default();
    let mut add = |name: &str, field_type: DatabaseFieldType| {
        let (id, edit) = DatabaseSchema::add_field(name, field_type);
        schema.apply(&edit);
        id
    };
    add("Name", DatabaseFieldType::String);
    let start = add("Starts", DatabaseFieldType::Datetime);
    let end = add("Ends", DatabaseFieldType::Datetime);
    let schema = editor.create(&schema, BlockParent::Detached);
    let database = editor.create_block(
        NewBlock::of(
            &DatabaseContent::new(&Database::with_schema(schema)),
            BlockParent::Detached,
        )
        .named("Calendar"),
    );
    editor.set_parent(schema, BlockParent::Block(database));
    let view = editor.create(
        &DatabaseViewContent::new(&DatabaseView {
            kind: DatabaseViewKind::Calendar,
            calendar_start: Some(start.into()),
            calendar_end: Some(end.into()),
            ..DatabaseView::of(database)
        }),
        editor.here(),
    );
    editor.set_parent(database, BlockParent::Block(view));
    view
}
