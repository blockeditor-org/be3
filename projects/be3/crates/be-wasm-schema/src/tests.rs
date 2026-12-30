use super::*;
use crate::frozen_example::FrozenPoint;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::Duration;
use uuid::Uuid;

fn kind<T>(result: Result<T, Error>) -> ErrorKind {
    match result {
        Ok(_) => panic!("decoded"),
        Err(error) => error.kind,
    }
}

fn bytes<T: Encode + ?Sized>(value: &T) -> Vec<u8> {
    encode(value).expect("encodes")
}

/// What `encode` writes for a value of wire type `wire` whose own bytes are `contents`.
fn outermost(wire: Wire, contents: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.raw_field(Key::new(1), wire, contents);
    w.into_bytes()
}

/// An older build's view of a person.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct PersonV1 {
    name: String,
    age: u32,
}

/// A newer build's: two fields more.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct PersonV2 {
    name: String,
    age: u32,
    email: Option<String>,
    tags: Vec<String>,
}

/// The older build again, keeping what it does not know.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct PersonKeeping {
    name: String,
    age: u32,
    #[schema(unknown)]
    rest: Unknown,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
enum ShapeV1 {
    #[schema(default)]
    Dot,
    Circle(f64),
    #[schema(unknown)]
    Other(UnknownVariant),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ShapeV2 {
    #[schema(default)]
    Dot,
    Circle(f64),
    Square {
        side: f64,
        label: String,
    },
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ClosedShape {
    Dot,
    Circle(f64),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Holder {
    shape: ClosedShape,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct HolderOfHolder {
    holder: Holder,
}

/// An older build's setting.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingV1 {
    name: String,
}

/// A newer build's, with a field older builds must not read past.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingV2 {
    name: String,
    #[schema(critical)]
    unit: u32,
}

/// Another newer build's, with a field older builds may read past but must not write back.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingV3 {
    name: String,
    #[schema(no_copy)]
    checksum: u32,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingKeeping {
    name: String,
    #[schema(unknown)]
    rest: Unknown,
}

/// A setting an older build holds without reading it.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct KeepsSetting {
    setting: Kept<SettingV1>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct HasSetting {
    setting: SettingV2,
}

/// An older build's holder, reading the setting in place.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct HasOldSetting {
    setting: SettingV1,
}

/// A type that knows no fields, keeping all of them.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct KeepsAll {
    #[schema(unknown)]
    rest: Unknown,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Narrow {
    count: u32,
    ratio: f32,
    offsets: Vec<i16>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Wide {
    count: u64,
    ratio: f64,
    offsets: Vec<i64>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
enum ModeV1 {
    Off,
    #[schema(unknown)]
    Other(UnknownVariant),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ModeV2 {
    Off,
    On,
    #[schema(critical)]
    Strict(u8),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Drawing {
    shape: ShapeV2,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Wrapper {
    inner: PersonV1,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Config {
    #[schema(default = true)]
    enabled: bool,
    #[schema(default = 7)]
    retries: u32,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Blob {
    data: Vec<u8>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Borrowed<'a> {
    name: &'a str,
    data: &'a [u8],
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Opt {
    count: Option<u32>,
    nested: Option<Option<u32>>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Id(u64);

/// A number written as its field, alone and in lists.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Wrap(u32);

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct WrapByte(u8);

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Nothing;

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Pair<T> {
    first: T,
    second: T,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Tree {
    value: i32,
    children: Vec<Tree>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Linked {
    to: Reference,
    many: Vec<Reference>,
    child: Option<Box<Linked>>,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Everything {
    flag: bool,
    small: u8,
    negative: i64,
    huge: u128,
    letter: char,
    ratio: f32,
    id: Id,
    key: [u8; 4],
    chunks: Vec<Vec<u8>>,
    names: BTreeMap<String, Vec<u8>>,
    counts: HashMap<String, u32>,
    seen: BTreeSet<u16>,
    tags: HashSet<String>,
    pair: (u8, String),
    triple: (bool, i16, Option<u8>),
    pairs: Pair<String>,
    shape: ShapeV2,
    boxed: Box<PersonV1>,
    shared: std::sync::Arc<String>,
    nothing: Nothing,
    unit: (),
    nonzero: std::num::NonZeroU32,
    waited: Duration,
    uuid: Uuid,
    letters: Vec<char>,
    flags: Vec<bool>,
    wide: Vec<u128>,
}

/// One of each kind of value.
fn everything() -> Everything {
    Everything {
        flag: true,
        small: 200,
        negative: -12345,
        huge: u128::MAX - 3,
        letter: 'é',
        ratio: 0.25,
        id: Id(42),
        key: [9, 8, 7, 6],
        chunks: vec![vec![], vec![1], vec![2, 3]],
        names: BTreeMap::from([("x".to_owned(), vec![255]), ("y".to_owned(), vec![])]),
        counts: HashMap::from([("a".to_owned(), 1), ("b".to_owned(), 0)]),
        seen: BTreeSet::from([3, 1, 2]),
        tags: HashSet::from(["red".to_owned(), "blue".to_owned()]),
        pair: (1, "one".into()),
        triple: (true, -2, None),
        pairs: Pair {
            first: "a".into(),
            second: "b".into(),
        },
        shape: ShapeV2::Square {
            side: -1.0,
            label: "s".into(),
        },
        boxed: Box::new(PersonV1 {
            name: String::new(),
            age: 0,
        }),
        shared: std::sync::Arc::new("shared".into()),
        nothing: Nothing,
        unit: (),
        nonzero: std::num::NonZeroU32::new(9).unwrap(),
        waited: Duration::new(3, 250),
        uuid: Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef),
        letters: vec!['a', 'ß', '🦀'],
        flags: vec![false, true],
        wide: vec![1, u128::MAX],
    }
}

fn person_v2() -> PersonV2 {
    PersonV2 {
        name: "Ada".into(),
        age: 36,
        email: Some("ada@example.com".into()),
        tags: vec!["maths".into(), "engines".into()],
    }
}

fn chain(depth: usize) -> Tree {
    let mut tree = Tree {
        value: 0,
        children: Vec::new(),
    };
    for value in 1..depth {
        tree = Tree {
            value: value as i32,
            children: vec![tree],
        };
    }
    tree
}

/// A deterministic stream of bytes (xorshift), so the test is the same every run.
fn noise(seed: u64, length: usize) -> Vec<u8> {
    let mut state = seed | 1;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}

mod a_canonical_decode_refuses_any_other_bytes;
mod a_closed_enum_refuses_variants_it_does_not_know;
mod a_descriptor_says_nothing_of_the_order_members_are_declared_in;
mod a_field_takes_a_default_of_its_own;
mod a_field_travels_as_another_type;
mod a_frozen_record_reads_back_as_it_was_written;
mod a_frozen_type_is_checked_against_its_record;
mod a_frozen_type_its_lock_does_not_call_frozen_is_told;
mod a_generic_type_is_frozen_exactly_when_what_it_is_given_is;
mod a_header_reads_without_the_bytes_after_it;
mod a_held_field_reads_as_it_does_in_a_message;
mod a_kept_value_fails_only_whoever_asks_for_it;
mod a_later_build_may_change_what_older_builds_still_read;
mod a_later_build_may_not_change_what_older_builds_would_misread;
mod a_length_is_written_in_its_shortest_form;
mod a_list_of_a_type_written_as_another_is_a_list_of_the_other;
mod a_list_of_numbers_is_their_memory;
mod a_mirror_travels_as_what_it_mirrors_and_back;
mod a_missing_field_decodes_as_its_default;
mod a_missing_field_with_no_default_is_an_error_naming_where;
mod a_no_copy_field_is_read_past_but_never_written_back;
mod a_number_widens_but_never_narrows;
mod a_reader_keeps_unknown_fields_and_writes_them_back_in_place;
mod a_reader_refuses_what_it_must_understand_and_does_not;
mod a_reader_skips_fields_it_does_not_know;
mod a_result_is_a_value_or_an_error;
mod a_type_describes_its_bytes;
mod a_type_that_holds_itself_is_described_once;
mod a_unit_variant_and_an_empty_message_are_a_key_alone;
mod a_variants_field_may_have_any_name;
mod a_variants_value_and_what_holds_a_type_travel_as_another_type;
mod an_integer_takes_the_fewest_bytes_that_hold_it;
mod an_open_enum_keeps_variants_it_does_not_know;
mod block_references_are_found_without_the_schema;
mod borrowed_fields_point_into_the_input;
mod bytes_are_dumped_by_their_type;
mod bytes_travel_as_one_run;
mod decoding_allocates_within_a_budget;
mod deep_nesting_is_refused_both_ways_not_a_stack_overflow;
mod every_kind_of_value_reads_back;
mod examples_are_one_of_each_kind;
mod fuzzed_inputs_never_panic_and_built_values_read_back;
mod golden_bytes_must_decode_and_encode_again_as_themselves;
mod malformed_input_is_refused;
mod mapping_references_replaces_each_in_place_and_nothing_else;
mod shapes_read_back_as_they_are_written;
mod shared_text_and_lists_read_back;
mod some_of_a_default_is_not_none;
mod the_encoding_changes_only_with_its_version;
mod the_length_is_known_before_writing;
mod the_lockfile_numbers_a_frozen_type;
mod the_same_value_is_always_the_same_bytes;
mod what_an_older_build_refuses_of_a_later_one_is_told_from_damage;
mod what_is_beside_the_outermost_value_is_read_as_a_field_is;

/// `compatible` allows the change, every example of `Old`, encoded, decodes as `New`, and each of
/// `New` that `Old` refuses is told from damage.
fn allowed<Old, New>()
where
    Old: Encode + for<'de> Decode<'de>,
    New: Encode + for<'de> Decode<'de>,
{
    let (old, new) = (std::any::type_name::<Old>(), std::any::type_name::<New>());
    let errors = compatible(&Descriptor::of::<Old>(), &Descriptor::of::<New>());
    assert!(errors.is_empty(), "{old} to {new}: {errors:#?}");
    let examples = Old::examples(frozen::EXAMPLE_DEPTH);
    assert!(!examples.is_empty(), "{old} has no examples");
    for example in examples {
        let bytes = bytes(&example);
        if let Err(error) = decode::<New>(&bytes) {
            panic!(
                "{old} to {new}: {} does not decode: {error}",
                frozen::hex(&bytes)
            );
        }
    }
    for example in New::examples(frozen::EXAMPLE_DEPTH) {
        if let Err(error) = decode::<Old>(&bytes(&example)) {
            assert!(error.is_newer(), "{new} as {old} is damaged: {error}");
        }
    }
}
/// `allowed`, and `Old` refuses `value`, as what a newer build wrote.
fn refused<Old, New>(value: New)
where
    Old: Encode + for<'de> Decode<'de>,
    New: Encode + for<'de> Decode<'de>,
{
    allowed::<Old, New>();
    let (old, new) = (std::any::type_name::<Old>(), std::any::type_name::<New>());
    match decode::<Old>(&bytes(&value)) {
        Ok(_) => panic!("{old} reads a {new} it was to refuse"),
        Err(error) => assert!(error.is_newer(), "{new} as {old} is damaged: {error}"),
    }
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SizedV1 {
    size: std::num::NonZeroU32,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SizedV2 {
    size: u32,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SizesV1 {
    sizes: [u32; 2],
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SizesV2 {
    sizes: Vec<u32>,
}
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
struct KeyNear {
    at: u32,
}
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
struct KeyFar {
    at: u32,
    far: bool,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ToneClosed {
    Plain,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
enum ToneV1 {
    Plain,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
enum ToneV2 {
    Plain,
    Loud,
}
/// `PersonV2` with `email` retired in the lockfile.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct PersonRetired {
    name: String,
    age: u32,
    tags: Vec<String>,
}
/// `SettingV2` with its must-understand `unit` retired in the lockfile.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingRetired {
    name: String,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
enum ModeCritical {
    Off,
    #[schema(critical)]
    On,
    #[schema(unknown)]
    Other(UnknownVariant),
}
/// `ModeCritical` with its must-understand `On` retired in the lockfile.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
enum ModeRetired {
    Off,
    #[schema(unknown)]
    Other(UnknownVariant),
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
enum ModeGrown {
    Off,
    On,
    #[schema(unknown)]
    Other(UnknownVariant),
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Unit {
    Dot,
}
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Grown {
    Dot { radius: Option<f64> },
}
