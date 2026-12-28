use super::*;

/// One row for each change `compatible` allows whose newer values an older build may refuse.
#[test]
fn what_an_older_build_refuses_of_a_later_one_is_told_from_damage() {
    use std::num::NonZeroU32;
    // Wider numbers, alone, in a field and in packed lists.
    refused::<u8, u16>(u16::MAX);
    refused::<u16, u32>(u32::MAX);
    refused::<u32, u64>(u64::MAX);
    refused::<u64, u128>(u128::MAX);
    refused::<i8, i16>(i16::MIN);
    refused::<i16, i32>(i32::MIN);
    refused::<i32, i64>(i64::MIN);
    refused::<i64, i128>(i128::MIN);
    refused::<f32, f64>(1.5);
    refused::<Narrow, Wide>(crate::example(1).expect("it has one"));
    refused::<Vec<u16>, Vec<u32>>(vec![1]);
    refused::<Vec<u32>, Vec<u64>>(vec![1]);
    refused::<Vec<u64>, Vec<u128>>(vec![1]);
    refused::<Vec<i8>, Vec<i16>>(vec![1]);
    refused::<Vec<i16>, Vec<i32>>(vec![1]);
    refused::<Vec<i32>, Vec<i64>>(vec![1]);
    refused::<Vec<i64>, Vec<i128>>(vec![1]);
    refused::<Vec<f32>, Vec<f64>>(vec![1.0]);
    refused::<[u32; 2], [u64; 2]>([1, 2]);
    // A nonzero number that may be zero, which a field leaves out.
    refused::<NonZeroU32, u32>(0);
    refused::<NonZeroU32, std::num::NonZeroU64>(std::num::NonZeroU64::MAX);
    refused::<SizedV1, SizedV2>(SizedV2 { size: 0 });
    // An array of another length, none of it in a field too.
    refused::<[u8; 4], Vec<u8>>(vec![1; 5]);
    refused::<[u32; 2], Vec<u32>>(vec![1]);
    refused::<SizesV1, SizesV2>(SizesV2 { sizes: Vec::new() });
    // Bytes that are no text.
    refused::<String, Vec<u8>>(vec![0xff]);
    // Something where nothing was.
    refused::<(), Option<u32>>(Some(1));
    refused::<(), PersonV2>(crate::example(1).expect("it has one"));
    // Any of these within what holds others.
    refused::<Option<u32>, Option<u64>>(Some(u64::MAX));
    refused::<(u8, u32), (u8, u64)>((1, u64::MAX));
    refused::<Result<u32, u8>, Result<u64, u8>>(Ok(u64::MAX));
    refused::<Result<u8, u32>, Result<u8, u64>>(Err(u64::MAX));
    refused::<BTreeMap<u8, u32>, BTreeMap<u8, u64>>(BTreeMap::from([(1, u64::MAX)]));
    refused::<BTreeMap<u32, u8>, BTreeMap<u64, u8>>(BTreeMap::from([(u64::MAX, 1)]));
    refused::<Vec<(u8, u32)>, Vec<(u8, u64)>>(vec![(1, u64::MAX)]);
    // Keys and items told apart by a field an older build does not know.
    let keys = [false, true].map(|far| KeyFar { at: 1, far });
    refused::<BTreeMap<KeyNear, u8>, BTreeMap<KeyFar, u8>>(keys.map(|key| (key, 1)).into());
    refused::<BTreeSet<KeyNear>, BTreeSet<KeyFar>>(keys.into());
    // A field that must be understood, and a variant.
    refused::<SettingV1, SettingV2>(SettingV2 {
        name: String::new(),
        unit: 1,
    });
    refused::<ToneV1, ToneV2>(ToneV2::Loud);
}
