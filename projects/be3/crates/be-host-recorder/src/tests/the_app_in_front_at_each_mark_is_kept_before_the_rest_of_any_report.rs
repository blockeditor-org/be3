use super::*;
use crate::archive::by_use;

/// The roots first, then what was in front at each mark, by when that was or by its last step where
/// nothing says so, then the rest.
#[test]
fn the_app_in_front_at_each_mark_is_kept_before_the_rest_of_any_report() {
    let guest = |guest: &str, front: Option<u64>, last: u64| Recorded {
        guest: guest.to_owned(),
        front,
        last,
        ..Recorded::default()
    };
    let older = [
        guest("files", None, 8),
        guest("text", None, 9),
        guest("root", None, 1),
    ];
    let newer = [
        guest("root", None, 19),
        guest("files", Some(12), 18),
        guest("settings", None, 17),
        guest("canvas", Some(14), 14),
    ];
    let named = BTreeMap::from([(1, older.to_vec()), (2, newer.to_vec())]);
    let by_use = by_use(&[2, 1], &named).into_iter();
    let by_use: Vec<_> = by_use
        .map(|(report, of)| (report, of.guest.as_str()))
        .collect();
    assert_eq!(
        by_use,
        [
            (2, "root"),
            (1, "root"),
            (2, "canvas"),
            (1, "text"),
            (2, "files"),
            (2, "settings"),
            (1, "files"),
        ]
    );
}
