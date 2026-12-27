use super::*;

/// `compatible` allows the change, and every example of `Old`, encoded, decodes as `New`.
fn allowed<Old: Encode, New: for<'de> Decode<'de>>() {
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
}

#[test]
fn a_later_build_may_change_what_older_builds_still_read() {
    // Fields added that decode when missing; names changed; numbers widened, in fields and in
    // packed lists.
    allowed::<PersonV1, PersonV2>();
    allowed::<Narrow, Wide>();
    allowed::<PersonV1, PersonKeeping>();
    // The outermost value too, which is a field.
    allowed::<f32, f64>();
    allowed::<Wrap, Id>();
    allowed::<std::num::NonZeroU32, u64>();
    // A variant added to an open enum, and a unit variant become a struct variant.
    allowed::<ModeV1, ModeGrown>();
    allowed::<Unit, Grown>();
    // One added to an enum that grows, and a closed one that grows from then on.
    allowed::<ToneV1, ToneV2>();
    allowed::<ToneClosed, ToneV1>();
    // A newtype for its field, text read as bytes, an array as a list.
    allowed::<Id, u64>();
    allowed::<u64, Id>();
    allowed::<String, Vec<u8>>();
    allowed::<[u8; 4], Vec<u8>>();
    allowed::<std::num::NonZeroU64, u64>();
    // A list's items as a newtype or a pointer, which are a list of what they hold.
    allowed::<Vec<u32>, Vec<Wrap>>();
    allowed::<Vec<Wrap>, Vec<u32>>();
    allowed::<Vec<u32>, Vec<Box<u32>>>();
    allowed::<Vec<u8>, Vec<WrapByte>>();
    // Members retired that an older build reads as missing, even must-understand ones, which
    // data written before still holds.
    allowed::<PersonV2, PersonRetired>();
    allowed::<SettingV2, SettingRetired>();
    allowed::<ModeCritical, ModeRetired>();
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
