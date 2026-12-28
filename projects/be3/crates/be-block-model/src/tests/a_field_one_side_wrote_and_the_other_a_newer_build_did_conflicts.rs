use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Gauge {
    size: u32,
    label: String,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct WiderGauge {
    size: u64,
    label: String,
}

/// A value and what is kept in place of one this build does not read are one: where a side has the
/// one and the other the other, one of them stands, whole, and is told as a conflict.
#[test]
fn a_field_one_side_wrote_and_the_other_a_newer_build_did_conflicts() {
    let gauge = |size: u32| {
        Document::new(&Gauge {
            size,
            label: String::new(),
        })
    };
    let newer = |label: &str| {
        let newer = Document::new(&WiderGauge {
            size: u64::MAX,
            label: label.to_owned(),
        });
        Document::<Gauge>::from_bytes(&newer.to_bytes()).expect("it loads")
    };
    let (base, written, newer, labelled) = (gauge(3), gauge(5), newer(""), newer("tall"));
    assert_eq!(newer.misread(), Some(Misread::Newer));

    let merge = Document::merge;
    assert_eq!(merge(&base, &written, &newer), (written.clone(), 1));
    assert_eq!(merge(&base, &newer, &written), (newer.clone(), 1));
    let (merged, conflicts) = merge(&base, &written, &labelled);
    assert_eq!((merged.root().size, conflicts), (5, 1));
    assert_eq!(merged.root().label, "tall");
    let toward = Document::merged_toward(&base, &written, &newer);
    assert_eq!(toward, Ok(newer.clone()));

    // Changed on one side alone, that is no conflict.
    for (ours, theirs) in [(&base, &newer), (&newer, &base)] {
        assert_eq!(merge(&base, ours, theirs), (newer.clone(), 0));
    }
    for (ours, theirs) in [(&newer, &written), (&written, &newer)] {
        assert_eq!(merge(&newer, ours, theirs), (written.clone(), 0));
    }
}
