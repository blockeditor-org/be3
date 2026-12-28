use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Track {
    counts: Series<u32>,
    lows: Series<i16>,
    depths: Series<f32>,
    names: Map<u32, u32>,
    title: String,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct WiderTrack {
    counts: Series<u64>,
    lows: Series<i32>,
    depths: Series<f64>,
    names: Map<u32, u64>,
    title: String,
}

/// A series' numbers are read by a later build that made them wider, and one an older build cannot
/// hold is a newer one's to it, a map's entry too: neither is written over.
#[test]
fn a_number_a_later_build_made_wider_is_told_from_damage() {
    let (old, new) = (
        be_wasm_schema::Descriptor::of::<Track>(),
        be_wasm_schema::Descriptor::of::<WiderTrack>(),
    );
    assert_eq!(be_wasm_schema::compatible(&old, &new), Vec::<String>::new());

    let track = Document::new(&Track {
        counts: vec![1, u32::MAX].into(),
        lows: vec![-2, i16::MIN].into(),
        depths: vec![0.5, -1.25].into(),
        names: [(1, 9)].into_iter().collect(),
        title: "one".to_owned(),
    });
    let wider = WiderTrack {
        counts: vec![1, u64::from(u32::MAX)].into(),
        lows: vec![-2, i32::from(i16::MIN)].into(),
        depths: vec![0.5, -1.25].into(),
        names: [(1, 9)].into_iter().collect(),
        title: "one".to_owned(),
    };
    let read = Document::<WiderTrack>::from_bytes(&track.to_bytes()).expect("it loads");
    assert_eq!(read, Document::new(&wider));

    let bytes = Document::new(&WiderTrack {
        names: [(1, u64::MAX)].into_iter().collect(),
        ..wider
    })
    .to_bytes();
    let mut older = Document::<Track>::from_bytes(&bytes).expect("it loads");
    let kept = older.tree().object(ObjectId::ROOT).unwrap().kept();
    let misread: Vec<_> = kept.fields.values().map(|field| field.misread).collect();
    assert_eq!(misread, [Some(Misread::Newer); 3]);
    let names = older.field(ObjectId::ROOT, Track::NAMES);
    assert_eq!(names.misread(&1), Some(Misread::Newer));
    older.apply(&Track::NAMES.put(ObjectId::ROOT, &1, None).into());
    assert_eq!(older.to_bytes(), bytes);
}
