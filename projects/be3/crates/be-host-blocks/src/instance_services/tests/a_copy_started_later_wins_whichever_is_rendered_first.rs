use super::*;

use be_sdk_api::ClipItem;
use be_sdk_api::shell_types::CopiedItems;

/// The copy started last is the one the root is handed, whichever editor started it, one
/// editor's own among them: one still
/// rendered then arrives too late, and one the root has not taken goes.
#[test]
fn a_copy_started_later_wins_whichever_is_rendered_first() {
    let services = Services::default();
    let (canvas, text) = (EditorInstanceId(1), EditorInstanceId(2));
    let copied = |services: &Services| -> Vec<Asked> {
        let taken = services.take(usize::MAX);
        taken.into_iter().map(|(_, _, asked)| asked).collect()
    };
    let words = |copy| CopiedItems {
        copy,
        items: vec![ClipItem::text("words")],
    };
    let picture = |copy| CopiedItems {
        copy,
        items: vec![ClipItem::png(vec![1])],
    };
    let of_words = [Asked::Copy(vec![ClipItem::text("words")])];

    services.copying(canvas, 1);
    services.copying(text, 1);
    services.copy(text, words(1));
    services.copy(canvas, picture(1));
    assert_eq!(copied(&services), of_words);

    services.copying(canvas, 2);
    services.copy(canvas, picture(2));
    services.copying(text, 2);
    assert!(copied(&services).is_empty(), "not taken before the next");
    services.copy(text, words(2));
    assert_eq!(copied(&services), of_words);

    services.copying(text, 3);
    services.copying(text, 4);
    services.copy(text, picture(3));
    services.copy(text, words(4));
    assert_eq!(copied(&services), of_words);
}
