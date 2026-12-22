use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use be_wasm_schema::{Reference, Schema, Unknown, UnknownVariant};
use uuid::Uuid;

use super::*;

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Place {
    x: f32,
    y: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Look {
    #[default]
    #[schema(default)]
    Plain,
    Named(String),
    Spread {
        gap: u16,
        columns: Option<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Id(Uuid);

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Everything {
    flag: bool,
    small: u8,
    negative: i64,
    large: u64,
    huge: u128,
    lowest: i128,
    letter: char,
    ratio: f32,
    third: f64,
    unbounded: f64,
    id: Id,
    to: Reference,
    key: [u8; 3],
    bytes: Vec<u8>,
    ratios: Vec<f32>,
    letters: Vec<char>,
    flags: Vec<bool>,
    words: Vec<String>,
    names: BTreeMap<String, Place>,
    counts: HashMap<u16, u32>,
    seen: BTreeSet<u16>,
    pair: (u8, String, Option<Place>, Look),
    looks: Vec<Look>,
    place: Place,
    maybe: Option<u8>,
    deeper: Option<Option<u8>>,
    held: Vec<Option<Option<u8>>>,
    unit: Option<()>,
    waited: Duration,
    nonzero: std::num::NonZeroU32,
    result: Result<u8, String>,
    #[schema(default = Some(3))]
    chosen: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Settings {
    size: u32,
    places: Vec<Place>,
    look: Option<Look>,
}

/// What a newer build's `Newer` is to this one.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Older {
    #[schema(unknown)]
    rest: Unknown,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Newer {
    added: String,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
enum OlderMode {
    #[schema(unknown)]
    Other(UnknownVariant),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerMode {
    Added(u8),
}

/// A file whose own type is serde's.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Outer {
    name: String,
    #[serde(default, with = "crate::within")]
    settings: Settings,
}

fn everything() -> Everything {
    Everything {
        flag: true,
        small: 7,
        negative: -40_000,
        large: u64::MAX,
        huge: u128::MAX,
        lowest: i128::MIN,
        letter: 'é',
        ratio: 0.1,
        third: 1.0 / 3.0,
        unbounded: f64::NEG_INFINITY,
        id: Id(Uuid::from_u128(1)),
        to: Reference([0xab; 16]),
        key: [1, 0, 3],
        bytes: vec![0, 255],
        ratios: vec![0.1, -2.5],
        letters: vec!['a', '"'],
        flags: vec![true, false],
        words: vec!["one".into(), String::new()],
        names: BTreeMap::from([
            ("home".into(), Place { x: 1.0, y: 0.0 }),
            ("origin".into(), Place::default()),
        ]),
        counts: HashMap::from([(2, 5)]),
        seen: BTreeSet::from([1, 600]),
        pair: (0, String::new(), None, Look::Plain),
        looks: vec![
            Look::Plain,
            Look::Named("Wide".into()),
            Look::Spread {
                gap: 4,
                columns: None,
            },
        ],
        place: Place::default(),
        maybe: Some(0),
        deeper: Some(None),
        held: vec![None, Some(None), Some(Some(2))],
        unit: Some(()),
        waited: Duration::from_millis(1500),
        nonzero: std::num::NonZeroU32::new(9).unwrap(),
        result: Err("why".into()),
        chosen: None,
    }
}
mod a_field_left_out_is_its_default;
mod a_field_the_type_does_not_have_is_refused_or_written_back;
mod a_serde_type_holds_a_schema_value;
mod a_text_that_is_not_the_type_says_where_and_why;
mod every_kind_of_value_reads_back;
mod what_a_newer_build_added_is_kept_by_its_id;
