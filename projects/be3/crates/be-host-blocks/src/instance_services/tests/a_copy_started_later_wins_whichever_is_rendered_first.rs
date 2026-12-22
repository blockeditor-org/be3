use super::*;

use be_sdk_api::ClipItem;

/// The copy started last is the one the root is handed, whichever editor started it: one still
/// rendered then arrives too late, and one the root has not taken goes.
#[test]
fn a_copy_started_later_wins_whichever_is_rendered_first() {
    let services = Services::default();
    let (canvas, text) = (EditorInstanceId(1), EditorInstanceId(2));
    let copied = |services: &Services| -> Vec<Asked> {
        let taken = services.take(usize::MAX);
        taken.into_iter().map(|(_, _, asked)| asked).collect()
    };
    let words = || vec![ClipItem::text("words")];

    services.copying(canvas);
    services.copying(text);
    services.copy(text, words());
    services.copy(canvas, vec![ClipItem::png(vec![1])]);
    assert_eq!(copied(&services), [Asked::Copy(words())]);

    services.copying(canvas);
    services.copy(canvas, vec![ClipItem::png(vec![1])]);
    services.copying(text);
    assert!(copied(&services).is_empty(), "not taken before the next");
    services.copy(text, words());
    assert_eq!(copied(&services), [Asked::Copy(words())]);
}
