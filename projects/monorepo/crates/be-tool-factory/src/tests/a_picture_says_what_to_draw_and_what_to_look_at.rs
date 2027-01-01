use super::pictures::{Source, parse};

#[test]
fn a_picture_says_what_to_draw_and_what_to_look_at() {
    let painting = |path, frame| Source::Painting { path, frame };
    let files = |before, after| Source::Files { before, after };
    let right = [
        ("a/b.paint: the list: no lines", painting("a/b.paint", None)),
        (
            "a/b.paint#2: the list: no lines",
            painting("a/b.paint", Some(2)),
        ),
        ("new.png: the list: no lines", files(None, "new.png")),
        (
            "old.png new.png: the list: no lines",
            files(Some("old.png"), "new.png"),
        ),
    ];
    for (picture, source) in right {
        assert_eq!(parse(picture), Ok((source, "the list: no lines")));
    }
    for wrong in [
        "a/b.paint",
        "a/b.paint: ",
        "a/b.paint#first: x",
        ": x",
        "a b c: x",
        "a.png: x\ny",
    ] {
        assert!(parse(wrong).is_err(), "{wrong}");
    }
}
