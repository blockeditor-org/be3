use super::*;
use std::collections::BTreeSet;

fn refused<Old: Encode, New: Encode>(containing: &str) {
    let errors = compatible(&Descriptor::of::<Old>(), &Descriptor::of::<New>());
    assert!(
        errors.iter().any(|error| error.contains(containing)),
        "no error mentions {containing:?}: {errors:#?}"
    );
}

#[test]
fn a_later_build_may_not_change_what_older_builds_would_misread() {
    refused::<Wide, Narrow>("count was `u64` and cannot become `u32`");
    refused::<SettingV1, SettingLinked>("to was added, so it must decode when missing");
    refused::<SettingV1, SettingWithin>(
        "within was added and is critical, yet a struct or a tuple",
    );
    refused::<SettingV1, SettingBeside>(
        "beside was added and is critical, yet a struct or a tuple",
    );
    refused::<SettingV3, SettingFlagged>("changed whether it is critical or no_copy");
    refused::<PersonKeeping, PersonV1>("keeps its #[schema(unknown)] field");
    refused::<ShapeV1, ShapeV2>("keeps its #[schema(unknown)] case");
    refused::<ClosedShape, ShapeV2>(
        "is #[schema(closed)], so an older build could not read a new variant (Square)",
    );
    refused::<Config, ConfigLater>("default is what an older build reads");
    refused::<ShapeV2, ShapeOtherDefault>("default variant");
    // Bytes are not packed numbers, and a list of items reads only items of its wire type.
    refused::<Vec<u8>, Vec<u16>>("[] was `u8` and cannot become `u16`");
    refused::<Vec<std::num::NonZeroU32>, Vec<std::num::NonZeroU64>>("cannot become");
    refused::<u32, i64>("was `u32` and cannot become `i64`");
    refused::<PersonV1, Holder>("cannot become");
    refused::<SettingLinked, SettingUnlinked>(
        "to was retired, but an older build cannot read data without it",
    );
    // A set's items are read by their wire type, unlike packed numbers.
    refused_unreadable::<BTreeSet<i8>, BTreeSet<i16>>("[] was `i8` and cannot become `i16`");
}

/// Refused, and indeed unreadable: no example of `Old`, encoded, decodes as `New`.
fn refused_unreadable<Old: Encode, New: for<'de> Decode<'de>>(containing: &str) {
    refused::<Old, New>(containing);
    let examples = Old::examples(frozen::EXAMPLE_DEPTH);
    assert!(!examples.is_empty());
    for example in examples {
        assert!(decode::<New>(&bytes(&example)).is_err());
    }
}

/// `SettingLinked` with `to` retired, as the lockfile would have it.
struct SettingUnlinked;

impl Encode for SettingUnlinked {
    const WIRE: Wire = Wire::Message;
    const FROZEN: bool = false;

    fn encode(&self, _: &mut Writer) -> Result<(), Error> {
        Ok(())
    }

    fn describe(d: &mut Describer) -> Shape {
        d.define("be_wasm_schema::tests::a_later_build_may_not_change_what_older_builds_would_misread::SettingLinked".into(), |_| {
            Definition::Struct {
                keeps_unknown: false,
                fields: vec![
                    Member::new(1, "name", Shape::Text),
                    Member::retired(2, "to"),
                ],
            }
        })
    }
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingWithin {
    name: String,
    #[schema(critical)]
    within: SettingV1,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingBeside {
    name: String,
    #[schema(critical)]
    beside: (u32, bool),
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingFlagged {
    name: String,
    #[schema(critical)]
    checksum: u32,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct ConfigLater {
    #[schema(default = false)]
    enabled: bool,
    #[schema(default = 7)]
    retries: u32,
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ShapeOtherDefault {
    Dot,
    #[schema(default)]
    Circle,
    Square {
        side: f64,
        label: String,
    },
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SettingLinked {
    name: String,
    to: Reference,
}
