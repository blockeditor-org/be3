use std::time::{Duration, Instant};

use be_app_database::root::DatabaseRoot;
use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::{Input, Key, Keystroke, PointerButton, ScrollDelta, Vec2};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue, Made};
use be_type_database::database_schema::{DatabaseFieldType, HoldsFields};
use uuid::Uuid;

const ROWS: usize = 5_000;
const FRAMES: usize = 240;
const STEPS: usize = 60;
/// The row typed in, in view once the selection stepped down.
const TYPED: usize = STEPS;
const SIZE: Vec2 = Vec2::new(1_200.0, 800.0);
const SENTENCE: &str = "the quick brown fox jumps over the lazy dog ";

fn sheet(rows: usize) -> (DatabaseContent, Vec<Uuid>) {
    let mut database = DatabaseContent::default();
    let mut add = |name: &str, kind| {
        let (id, edit) = Database::add_field(name, kind);
        database.apply(&edit);
        id
    };
    let fields = vec![
        add("Name", DatabaseFieldType::String),
        add("Amount", DatabaseFieldType::Number),
        add("Done", DatabaseFieldType::Boolean),
        add("Note", DatabaseFieldType::String),
        add("Share", DatabaseFieldType::Number),
        add("Due", DatabaseFieldType::Date),
    ];
    for row in 0..rows {
        let cells = [
            (fields[0], DatabaseValue::String(format!("Row {row}"))),
            (fields[1], DatabaseValue::Number(row as f64 * 1.5)),
            (fields[2], DatabaseValue::Boolean(row % 3 == 0)),
            (fields[3], DatabaseValue::String(format!("note {row}"))),
            (fields[4], DatabaseValue::Number(row as f64 / 7.0)),
            (fields[5], DatabaseValue::Date(20_000 + row as i64)),
        ];
        database.apply(&Database::add_row(Made::default(), cells).1);
    }
    (database, fields)
}

fn open(rows: usize) -> (BeuiTest<DatabaseRoot>, Vec<Uuid>) {
    let mut test = BeuiTest::<DatabaseRoot>::editing(Uuid::new_v4())
        .timed()
        .with_size(SIZE);
    let (content, fields) = sheet(rows);
    test.hold(None, content);
    test.store().keep_history::<DatabaseContent>(None);
    test.run();
    test.settle();
    (test, fields)
}

fn frame(test: &mut BeuiTest<DatabaseRoot>, events: Vec<Input>) -> Duration {
    let started = Instant::now();
    test.step(events);
    started.elapsed()
}

fn press(key: Key) -> Vec<Input> {
    let event = |pressed| {
        Input::Key(Keystroke {
            key: Some(key),
            pressed,
            repeat: false,
            evdev: None,
            text: None,
        })
    };
    vec![event(true), event(false)]
}

fn report(name: &str, mut frames: Vec<Duration>) {
    frames.sort();
    let at = |share: f64| frames[((frames.len() - 1) as f64 * share).round() as usize];
    be_tool_bench::time(&format!("{ROWS}-rows.{name}.p50"), at(0.5));
    be_tool_bench::time(&format!("{ROWS}-rows.{name}.p90"), at(0.9));
    println!(
        "{name:<10} p50 {:>8.2?} p90 {:>8.2?} max {:>8.2?}",
        at(0.5),
        at(0.9),
        at(1.0),
    );
}

fn select(test: &mut BeuiTest<DatabaseRoot>, row: usize, field: Uuid) {
    test.click(format!("database-view.cell.{row}.{field}"));
    test.settle();
}

fn main() {
    let started = Instant::now();
    let (mut test, fields) = open(ROWS);
    let took = started.elapsed();
    be_tool_bench::time(&format!("{ROWS}-rows.open"), took);
    println!("open       {took:>8.2?}");

    let over = test.rect_of("database-view.spreadsheet").center();
    frame(&mut test, vec![Input::PointerMoved(over)]);
    let scroll = (0..FRAMES).map(|_| {
        let by = Vec2::new(0.0, -90.0);
        frame(&mut test, vec![Input::Scroll(ScrollDelta::Pixels(by))])
    });
    report("scroll", scroll.collect());
    let below = test.rect_of("database-view.spreadsheet");
    let shown = (0..ROWS).filter(|row| {
        let cell = format!("database-view.cell.{row}.{}", fields[0]);
        test.shown(&cell) && below.contains(test.rect_of(&cell).center())
    });
    println!("           now at row {:?}", shown.min());
    drop(test);

    let (mut test, fields) = open(ROWS);
    select(&mut test, 3, fields[0]);
    let steps = (0..STEPS).map(|_| frame(&mut test, press(Key::ArrowDown)));
    report("step", steps.collect());

    let name = fields[3];
    select(&mut test, TYPED, name);
    begin_typing(&mut test, name);
    let letters = SENTENCE.chars().cycle().take(STEPS);
    let typed = letters.map(|letter| frame(&mut test, vec![Input::Text(letter.to_string())]));
    report("type", typed.collect());
    let entered = (0..STEPS / 4).map(|index| {
        frame(&mut test, vec![Input::Text(index.to_string())]) + frame(&mut test, press(Key::Enter))
    });
    report("enter", entered.collect());
    test.settle();
    let rows = test.content::<DatabaseContent>(None);
    let first = rows.ids(ObjectId::ROOT, Database::ROWS)[TYPED];
    let held = rows
        .root()
        .rows
        .get(first)
        .and_then(|row| row.value(name).cloned());
    assert!(
        matches!(&held, Some(DatabaseValue::String(text)) if text.contains("brown")),
        "what was typed is in the cell: {held:?}"
    );
}

/// Gives the keyboard to where a cell is typed.
fn begin_typing(test: &mut BeuiTest<DatabaseRoot>, field: Uuid) {
    let bar = format!("database-view.cell-editor.field.{field}");
    let at = test.rect_of(&bar).center();
    test.down(at, PointerButton::Primary);
    test.up(at, PointerButton::Primary);
    test.settle();
}
