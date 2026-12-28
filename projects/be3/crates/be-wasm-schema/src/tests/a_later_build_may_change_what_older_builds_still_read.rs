use super::*;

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
