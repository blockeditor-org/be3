use super::*;

/// What is opened no more stays so for as long as a place shows it, and for a while after, as a tab
/// not in front has no place. What the person ended stopped nothing: it shares its app's instance.
#[test]
fn what_was_given_up_on_is_forgotten_in_time_once_no_place_shows_it() {
    let shown = thing(&up(1, ChildMode::Live).shown);
    let at = Duration::from_secs;
    let place = stops::ended(shown.clone(), "Canvas", at(0));
    assert_eq!(&*place, "Canvas was ended");
    assert_eq!(stops::apart(shown.clone(), at(1000)), None);
    assert_eq!(stops::given_up(&shown).as_ref(), Some(&place));
    drop(place);
    stops::ended(shown.clone(), "Canvas", at(1000));
    stops::apart(shown.clone(), at(1500));
    assert!(stops::given_up(&shown).is_some(), "a tab may be back");
    stops::apart(shown.clone(), at(1600));
    assert_eq!(stops::given_up(&shown), None);
}
