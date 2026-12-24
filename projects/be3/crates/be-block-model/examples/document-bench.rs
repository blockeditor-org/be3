//! What saving and loading realistic documents costs: the stored bytes, how they split into
//! parts, what a save after a small edit writes anew, and the time to encode and decode each, to
//! make an edit in a copy, to undo it, and to merge it with another.
//! `./scripts/buck run -m release //projects/be3/crates/be-block-model:example-document-bench`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use be_block_model::marks::{Expand, Name, Scope, Seed, Value};
use be_block_model::{
    Bounds, Document, Edit, Grid, List, Map, Model, ObjectId, RichText, Series, Text,
};
use be_wasm_schema::Schema;
use uuid::Uuid;

/// The least time each figure is the fastest run of.
const TIMED: Duration = Duration::from_millis(400);

/// How many edits, each to the document as it was, what an edit rewrites is averaged over.
const EDITS: usize = 32;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Checklist {
    items: List<ChecklistItem>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct ChecklistItem {
    text: String,
    done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Point {
    x: f32,
    y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Color {
    red: u8,
    green: u8,
    blue: u8,
    alpha: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum StrokeStyle {
    #[default]
    #[schema(default)]
    Solid,
    Dashed,
}

/// A drawing: many objects of many fields, most at their defaults, some long series.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Canvas {
    entities: List<Entity>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Entity {
    center: Point,
    size: Point,
    rotation: f32,
    block: Option<Uuid>,
    scale: f32,
    points: Series<Point>,
    pressures: Series<f32>,
    text: RichText,
    placeholder: String,
    stroke_color: Color,
    fill_color: Color,
    stroke_width: f32,
    stroke_style: StrokeStyle,
    locked: bool,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum DatabaseValue {
    Text(String),
    Number(f64),
    Checkbox(bool),
    Choice(Uuid),
}

/// A database: rows of values by field id.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Database {
    rows: List<BenchRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct BenchRow {
    values: Map<Uuid, DatabaseValue>,
    page: Option<Uuid>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct BenchNote {
    body: Text,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RichNote {
    body: RichText,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Drawing {
    pixels: Grid<[u8; 4]>,
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, below: u64) -> u64 {
        (self.next() >> 8) % below
    }

    fn unit(&mut self) -> f32 {
        self.below(1 << 20) as f32 / (1 << 20) as f32
    }

    fn uuid(&mut self) -> Uuid {
        Uuid::from_u64_pair(self.next(), self.next())
    }

    fn prose(&mut self, length: usize) -> String {
        let mut text = String::with_capacity(length + 10);
        while text.len() < length {
            for _ in 0..2 + self.below(9) {
                text.push(char::from(b'a' + self.below(26) as u8));
            }
            text.push(if self.below(13) == 0 { '\n' } else { ' ' });
        }
        text.truncate(length);
        text
    }

    /// `value`s of a list with ids of their own, the same on every run.
    fn list<T>(&mut self, count: usize, mut value: impl FnMut(&mut Self) -> T) -> List<T> {
        let values: Vec<_> = (0..count)
            .map(|_| (ObjectId::from_uuid(self.uuid()), value(self)))
            .collect();
        List::with_ids(values)
    }
}

fn main() {
    let mut random = Random(0x5eed);
    let checklist = Checklist {
        items: random.list(2_000, |random| ChecklistItem {
            text: random.prose(40),
            done: random.below(3) == 0,
        }),
    };
    measure("checklist", &checklist, |_, at| {
        let item = checklist.items[at * 2_000 / EDITS].id;
        ChecklistItem::TEXT.set(item, &"changed".to_owned()).into()
    });

    let canvas = Canvas {
        entities: random.list(500, |random| Entity {
            center: Point {
                x: random.unit() * 4_000.0,
                y: random.unit() * 4_000.0,
            },
            size: Point { x: 120.0, y: 80.0 },
            scale: 1.0,
            points: (0..200)
                .map(|_| Point {
                    x: random.unit(),
                    y: random.unit(),
                })
                .collect(),
            pressures: (0..200).map(|_| random.unit()).collect(),
            stroke_color: Color {
                red: 200,
                green: 30,
                blue: 30,
                alpha: 255,
            },
            stroke_width: 2.5,
            ..Entity::default()
        }),
    };
    measure("canvas", &canvas, |_, at| {
        let entity = canvas.entities[at * 500 / EDITS].id;
        Entity::ROTATION.set(entity, &1.5).into()
    });

    let shapes = Canvas {
        entities: random.list(2_000, |random| Entity {
            center: Point {
                x: random.unit() * 4_000.0,
                y: random.unit() * 4_000.0,
            },
            size: Point { x: 120.0, y: 80.0 },
            scale: 1.0,
            text: RichText::plain(random.prose(20)),
            stroke_width: 2.5,
            ..Entity::default()
        }),
    };
    measure("shapes", &shapes, |_, at| {
        let entity = shapes.entities[at * 2000 / EDITS].id;
        Entity::ROTATION.set(entity, &1.5).into()
    });

    let fields: Vec<Uuid> = (0..6).map(|_| random.uuid()).collect();
    let database = Database {
        rows: random.list(5_000, |random| BenchRow {
            values: fields
                .iter()
                .enumerate()
                .map(|(index, field)| {
                    let value = match index {
                        0 | 1 => DatabaseValue::Text(random.prose(24)),
                        2 | 3 => DatabaseValue::Number(f64::from(random.unit()) * 1_000.0),
                        4 => DatabaseValue::Checkbox(random.below(2) == 0),
                        _ => DatabaseValue::Choice(random.uuid()),
                    };
                    (*field, value)
                })
                .collect(),
            page: None,
        }),
    };
    measure("database", &database, |_, at| {
        let row = database.rows[at * 5_000 / EDITS].id;
        BenchRow::VALUES
            .put(row, &fields[2], Some(&DatabaseValue::Number(1.0)))
            .into()
    });

    let note = BenchNote {
        body: Text::new(random.prose(1 << 20)),
    };
    measure("text", &note, |document, at| {
        let typed = document
            .text(ObjectId::ROOT, BenchNote::BODY)
            .and_then(|body| body.insert(1, (at << 20) / EDITS, b"typed".to_vec()))
            .expect("the note has a middle");
        BenchNote::BODY.edit(ObjectId::ROOT, typed).into()
    });

    let marks: Vec<Seed> = (0..2_000)
        .map(|at| Seed {
            range: at * 100..at * 100 + 12,
            scope: Scope::Inline,
            expand: Expand::After,
            key: Name::new("bold"),
            value: Value::Bool(true),
        })
        .collect();
    let rich = RichNote {
        body: RichText::new(random.prose(200 << 10), marks),
    };
    measure("rich text", &rich, |document, at| {
        let typed = document
            .rich(ObjectId::ROOT, RichNote::BODY)
            .and_then(|body| {
                body.text
                    .insert(1, (at * 200 << 10) / EDITS, b"typed".to_vec())
            })
            .expect("the note has a middle");
        RichNote::BODY.edit(ObjectId::ROOT, typed).into()
    });

    let mut pixels = Grid::new(Bounds::new(0, 0, 1_000, 1_000));
    for (x, y) in pixels.bounds().points() {
        if (x / 50 + y / 50) % 2 == 0 {
            pixels.set(x, y, [(x / 50) as u8, (y / 50) as u8, 0, 255]);
        }
    }
    measure("grid", &Drawing { pixels }, |_, at| {
        let y = i32::try_from(at * 1_000 / EDITS).expect("a row of the grid");
        Drawing::PIXELS
            .paint(ObjectId::ROOT, [(500, y, [9, 9, 9, 255])])
            .into()
    });
}

/// `edit` makes the edit at each of `EDITS` places along the document.
fn measure<R: Model>(name: &str, root: &R, edit: impl Fn(&Document<R>, usize) -> Edit) {
    let document = Document::new(root);
    let bytes = document.to_bytes();
    // Loaded afresh each time: a document that was split before remembers how.
    let fresh = || Document::<R>::from_bytes(&bytes).expect("the document loads");
    let encode = fastest(fresh, |document| (document.to_parts(), document));
    let decode = fastest(|| (), |()| fresh());

    let loaded = fresh();
    let after = |edit: &Edit| {
        let mut edited = loaded.clone();
        edited.apply(edit);
        edited
    };
    let first = edit(&loaded, 0);
    let edited = fastest(|| (), |()| after(&first));
    let undo = loaded
        .step(&first)
        .expect("the edit changes something")
        .undo();
    let undone = fastest(
        || after(&first),
        |mut edited| {
            edited.apply(&undo);
            edited
        },
    );
    let (ours, theirs) = (after(&first), after(&edit(&loaded, EDITS / 2)));
    let merge = fastest(|| (), |()| Document::merge(&loaded, &ours, &theirs));

    let root = document.to_parts();
    let mut parts: Vec<(be_lib_parts::Hash, usize)> = root
        .all()
        .iter()
        .map(|part| (part.hash(), part.bytes().len()))
        .collect();
    let before: HashSet<_> = parts.iter().map(|(hash, _)| *hash).collect();
    parts.sort_by_key(|(_, length)| *length);
    let mut anew = Vec::new();
    for at in 0..EDITS {
        let mut edited = document.clone();
        edited.apply(&edit(&document, at));
        anew.extend(
            edited
                .to_parts()
                .all()
                .iter()
                .filter(|part| !before.contains(&part.hash()))
                .map(|part| part.bytes().len()),
        );
    }
    println!(
        "{name:>10}: {:>8} bytes in {:>3} parts (median {:>5}, largest {:>6}), \
         encode {:>7.3} ms, decode {:>7.3} ms, edit {:>7.3} ms, undo {:>7.3} ms, \
         merge {:>7.3} ms, an edit rewrites {:>6} bytes in {:.1} parts",
        bytes.len(),
        parts.len(),
        parts[parts.len() / 2].1,
        parts[parts.len() - 1].1,
        ms(encode),
        ms(decode),
        ms(edited),
        ms(undone),
        ms(merge),
        anew.iter().sum::<usize>() / EDITS,
        anew.len() as f64 / EDITS as f64,
    );
    for (does, taken) in [
        ("encode", encode),
        ("decode", decode),
        ("edit", edited),
        ("undo", undone),
        ("merge", merge),
    ] {
        be_tool_bench::time(&format!("document.{name}.{does}"), taken);
    }
}

/// The fastest run, without what dropping its answer takes.
fn fastest<T, A>(prepare: impl Fn() -> T, run: impl Fn(T) -> A) -> Duration {
    let started = Instant::now();
    let mut best = Duration::MAX;
    while started.elapsed() < TIMED {
        let prepared = prepare();
        let start = Instant::now();
        let answer = std::hint::black_box(run(prepared));
        best = best.min(start.elapsed());
        drop(answer);
    }
    best
}

fn ms(taken: Duration) -> f64 {
    taken.as_secs_f64() * 1000.0
}
