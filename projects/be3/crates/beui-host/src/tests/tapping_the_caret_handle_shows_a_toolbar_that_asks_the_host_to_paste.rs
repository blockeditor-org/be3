use super::*;
use crate::styled::*;

#[test]
fn tapping_the_caret_handle_shows_a_toolbar_that_asks_the_host_to_paste() {
    let (document, [input]) = toolbar_of(|| {
        [view! {
            <TextInput value="Hello" />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let text = harness.rect(
        harness
            .document()
            .api::<unstyled::TextInputApi>(input)
            .text(),
    );
    let start = pos2(text.left() + 1.0, text.center().y);
    harness.touch(TouchPhase::Start, start);
    harness.touch(TouchPhase::End, start);
    harness.frame(Vec::new());

    let area = harness
        .document()
        .api::<unstyled::TextInputApi>(input)
        .area();
    let handles = text_handles(&mut harness, area);
    let [handle] = handles[..] else {
        panic!("a caret placed by touch shows one handle, not {handles:?}");
    };
    harness.touch(TouchPhase::Start, handle);
    harness.touch(TouchPhase::End, handle);
    harness.frame(Vec::new());

    let toolbar = harness
        .document()
        .api::<unstyled::TextInputApi>(input)
        .toolbar(harness.document())
        .expect("tapping the caret handle shows its toolbar");
    assert!(
        find_text(harness.document(), toolbar, "Copy", Match::Exact).is_none(),
        "there is nothing to copy without a selection"
    );
    let paste =
        find_text(harness.document(), toolbar, "Paste", Match::Exact).expect("the toolbar pastes");
    let row = harness.center(paste);
    harness.touch(TouchPhase::Start, row);
    let output = harness.touch(TouchPhase::End, row);
    assert_eq!(
        output.paste,
        Some(be_lib_window_system::clipboard::PasteRequest::Asked)
    );
    assert_eq!(
        output.main().window.requests.pastes,
        [
            crate::clipboard::formats::TEXT_FRAGMENT,
            crate::clipboard::formats::TEXT
        ]
    );

    harness.frame(vec![Input::Paste(crate::ClipItem::text("Say "))]);
    assert_eq!(
        harness
            .document()
            .api::<styled::TextInputApi>(input)
            .value(),
        "Say Hello"
    );
}
