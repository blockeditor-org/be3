use super::*;

fn allowed<Old: Encode, New: Encode>() {
    let errors = compatible(&Descriptor::of::<Old>(), &Descriptor::of::<New>());
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn a_later_build_may_change_what_older_builds_still_read() {
    // Fields added that decode when missing; names changed; numbers widened.
    allowed::<PersonV1, PersonV2>();
    allowed::<Narrow, Wide>();
    allowed::<PersonV1, PersonKeeping>();
    // A variant added to an open enum, and a unit variant become a struct variant.
    allowed::<ModeV1, ModeGrown>();
    allowed::<Unit, Grown>();
    // A newtype for its field, text read as bytes, an array as a list.
    allowed::<Id, u64>();
    allowed::<u32, Id>();
    allowed::<String, Vec<u8>>();
    allowed::<[u8; 4], Vec<u8>>();
    allowed::<std::num::NonZeroU32, u64>();
    // A member retired that an older build reads as missing.
    allowed::<PersonV2, PersonRetiring>();
}

/// `PersonV2` with `email` retired, as the lockfile would have it.
struct PersonRetiring;

impl Encode for PersonRetiring {
    const WIRE: Wire = Wire::Message;
    const FROZEN: bool = false;

    fn encode(&self, _: &mut Writer) -> Result<(), Error> {
        Ok(())
    }

    fn describe(d: &mut Describer) -> Shape {
        d.define("be_wasm_schema::tests::PersonV2".into(), |d| Definition::Struct {
            keeps_unknown: false,
            fields: vec![
                Member::new(1, "name", Shape::Text),
                Member::new(2, "age", Shape::U32),
                Member::retired(3, "email"),
                Member::new(4, "tags", <Vec<String>>::describe(d)),
            ],
        })
    }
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
