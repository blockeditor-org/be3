use super::*;
use crate::embedded::presenting::Presenting;

const DECK: EditorInstanceId = EditorInstanceId(1);
const OTHER: EditorInstanceId = EditorInstanceId(2);

#[test]
fn presenting_ends_when_its_editor_closes_or_its_app_stops() {
    let mut presenting = Presenting::default();
    assert!(presenting.hear(DECK, true), "a presentation that begins");
    assert!(presenting.hear(OTHER, true));
    assert_eq!(
        presenting.last(),
        Some(OTHER),
        "the one that began last is topmost"
    );
    assert!(presenting.stop(OTHER), "stopping one that presents");
    assert!(!presenting.stop(OTHER), "and one that does not");
    assert!(
        !presenting.hear(OTHER, true),
        "what it said before it heard it was stopped does not begin it again"
    );
    assert_eq!(presenting.last(), Some(DECK));
    assert!(!presenting.hear(OTHER, false));

    assert!(presenting.hear(OTHER, true));
    presenting.stop(OTHER);
    presenting.forget(OTHER);
    assert!(
        presenting.hear(OTHER, true),
        "one opened anew was never stopped"
    );
    assert!(!presenting.hear(OTHER, false));

    presenting.close(DECK);
    assert!(
        !presenting.any(),
        "closed while it presents, it presents no more"
    );
    assert!(
        !presenting.hear(DECK, true),
        "what a closed editor says after, before its app handled the close, is not heard"
    );
    assert!(!presenting.presents(DECK));
    assert!(presenting.closed(DECK));

    assert!(presenting.hear(OTHER, true));
    presenting.fail();
    assert!(!presenting.any(), "an app that stopped presents nothing");
    assert!(
        !presenting.hear(OTHER, true),
        "nor does anything it said after count"
    );
}
