use super::*;

#[test]
fn a_long_text_is_named_by_its_start() {
    let named = |text: String| TextBlock::of(&text).name();
    let blank = "\n".repeat(5000);
    let unread = "---\n\n".repeat(400);
    assert_eq!(named(format!("{blank}Notes")).as_deref(), Some("Notes"));
    assert_eq!(named(format!("{unread}Notes")), None);
    // Its last whole line in reach is read, and not the one that goes past it.
    assert_eq!(named(format!("---\n\n{}[half", "x".repeat(1100))), None);
    let accents = named(format!("a{}", "\u{e9}".repeat(1000)));
    assert_eq!(accents, Some(format!("a{}", "\u{e9}".repeat(63))));
    for mark in [">", "[", "*", "- ", "`", "![", "<"] {
        let _ = named(mark.repeat(2000));
    }
}
