use crate::given::{NO_CONTENT, Stands, UNKNOWN, merged, stands};
use be_wasm_stack_api::{Given, GivenOf};
use uuid::Uuid;

/// A picture is drawn anew once for each change of what it shows, and goes once some of that cannot be
/// read any more, which only its listings say of blocks past those followed one by one.
#[test]
fn a_picture_given_something_that_stands_otherwise_is_drawn_anew_or_goes() {
    let block = Uuid::from_u128;
    let given = |of, was: &[u8]| Given {
        of,
        was: was.to_vec(),
    };
    let content = |was| given(GivenOf::Content(block(1)), was);
    let listing = GivenOf::Listing(b"a query".to_vec());
    let picture = [
        content(b"a head"),
        given(GivenOf::Access(block(2)), NO_CONTENT),
        given(listing.clone(), b"as listed"),
    ];
    let with = |of: &GivenOf, now: &'static [u8]| {
        let of = of.clone();
        move |asked: &GivenOf| (*asked == of).then_some(now)
    };
    assert_eq!(stands(&picture, |_| None), Stands::Same, "none is known");
    let own = &picture[0].of;
    assert_eq!(stands(&picture, with(own, b"a head")), Stands::Same);
    let edited = stands(&picture, with(own, b"another"));
    assert!(matches!(edited, Stands::Changed(_)));
    assert_eq!(edited, stands(&picture, with(own, b"another")), "once");
    assert_ne!(edited, stands(&picture, with(own, b"a third")));
    let label = &picture[1].of;
    assert_eq!(stands(&picture, with(label, NO_CONTENT)), Stands::Same);
    assert_eq!(stands(&picture, with(label, b"")), Stands::Gone);
    let relisted = with(&listing, b"another");
    assert!(matches!(stands(&picture, relisted), Stands::Changed(_)));

    // What was not known is not as anything is, nor as anything else not known.
    let unknown = stands(&[content(UNKNOWN)], with(own, UNKNOWN));
    assert!(matches!(unknown, Stands::Changed(_)));

    // An editor in the picture was given it as it stood once another drew it otherwise.
    let twice = |first, second| {
        let both = merged([content(first), content(second)]);
        stands(&both, with(own, b"a head"))
    };
    assert_eq!(twice(b"a head", b"a head"), Stands::Same);
    assert_eq!(twice(b"", b"a head"), Stands::Same, "one did not know");
    assert!(matches!(twice(b"a head", b"older"), Stands::Changed(_)));
    assert!(matches!(twice(b"older", b"a head"), Stands::Changed(_)));

    let access = (2..5000).map(|of| given(GivenOf::Access(block(of)), NO_CONTENT));
    let many = merged(
        [given(listing.clone(), b"as listed")]
            .into_iter()
            .chain(access),
    );
    assert!(many.len() < 2000, "{}", many.len());
    assert!(many.iter().any(|given| given.of == GivenOf::More));
    assert_eq!(stands(&many, with(&listing, b"as listed")), Stands::Same);
    assert_eq!(stands(&many, with(&listing, b"another")), Stands::Gone);
}
