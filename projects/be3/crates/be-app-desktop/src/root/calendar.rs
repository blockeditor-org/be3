use be_wasm_schema::Schema;

use be_sdk_beui::be_block_content::be_block_model::Map;
use be_sdk_beui::be_block_content::{ObjectId, Root};
use be_sdk_beui::be_block_content::{ViewRef, ViewStateKind};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::clock;
use be_sdk_beui::beui::datetime::{Date, DateTime, HourCycle, Time};
use be_sdk_beui::beui::icons::ICON_CALENDAR_DAYS;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::calendar::use_calendar_width;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockQuery, Editor, EditorExt, LiveExt, NewBlock, RelatedContent};
use be_sdk_database::{watch_fields, watch_title};
use be_sdk_shell::Workspace;
use be_type_database::database::{Cell, Database, DatabaseContent, DatabaseValue};
use be_type_database::database_schema::{DatabaseFieldType, HoldsFields};
use be_type_database::database_view::{ColumnRef, DatabaseView, DatabaseViewKind};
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
    /// None for one on the whole day.
    starts: Option<Time>,
    title: String,
}

#[component]
pub(crate) fn DesktopCalendar(workspace: Workspace, popover: PopupHandle) -> NodeId {
    let editor = workspace.editor();
    let block = calendar_block(editor);
    let today = create_memo(clock::today);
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
            workspace.open_block(block, Database::CONTENT_TYPE);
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
    let at = event.starts.map_or_else(
        || "All day".to_owned(),
        |starts| starts.format(HourCycle::H24),
    );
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
    let database = RelatedContent::<DatabaseContent>::following(editor, block);
    let start = database.field(Database::VIEW_ID, DatabaseView::CALENDAR_START);
    let start = create_memo(move || start.get().map(ColumnRef::id));
    let fields = watch_fields(database.objects(ObjectId::ROOT, Database::FIELDS));
    let title = watch_title(fields, database.field(ObjectId::ROOT, Database::TITLE));
    let rows = database.project(|database| {
        database
            .root()
            .rows
            .iter()
            .map(|row| row.values.clone())
            .collect::<Vec<Map<Uuid, Cell>>>()
    });
    create_memo(move || {
        let Some(start) = start.get() else {
            return Vec::new();
        };
        let title = title.get();
        let day = day.get();
        let mut events: Vec<DayEvent> = rows.with(|rows| {
            rows.iter()
                .filter_map(|values| {
                    let starts = values.get(&start)?.value()?;
                    let at = DateTime::from_minutes(starts.minutes()?);
                    let timed = matches!(starts, DatabaseValue::LocalDateTime(_));
                    let title = title
                        .and_then(|title| match values.get(&title)?.value() {
                            Some(DatabaseValue::String(text)) if !text.trim().is_empty() => {
                                Some(text.clone())
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| UNTITLED.to_owned());
                    (at.date == day).then_some(DayEvent {
                        starts: timed.then_some(at.time),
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
    let [(_, name), (start, starts), (end, ends)] = [
        ("Name", DatabaseFieldType::String),
        ("Starts", DatabaseFieldType::LocalDateTime),
        ("Ends", DatabaseFieldType::LocalDateTime),
    ]
    .map(|(name, field_type)| Database::add_field(name, field_type));
    let mut calendar = DatabaseContent::new(&Database::viewed(DatabaseView {
        kind: DatabaseViewKind::Calendar,
        calendar_start: Some(start.into()),
        calendar_end: Some(end.into()),
        ..DatabaseView::default()
    }));
    for edit in [name, starts, ends] {
        calendar.apply(&edit);
    }
    editor.create_block(NewBlock::of(&calendar, editor.here()).named("Calendar"))
}
