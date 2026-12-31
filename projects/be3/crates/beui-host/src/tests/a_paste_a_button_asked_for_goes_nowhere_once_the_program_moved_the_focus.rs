use super::*;
use crate::ClipItem;
use crate::clipboard::formats;
use crate::primitives::*;
use crate::reactive::*;
use be_lib_window_system::clipboard::PasteRequest;

/// A paste a button or a menu asked for can come late, once the person answered the browser: by
/// then a dialog or what the person pressed meanwhile may have the focus, which it was not for. One
/// answered with nothing holds up no other.
#[test]
fn a_paste_a_button_asked_for_goes_nowhere_once_the_program_moved_the_focus() {
    let _root = crate::reactive::RootScope::new();
    let heard = create_signal(Vec::<String>::new());
    let document = build_node(move || {
        let around = NodeRef::new();
        on_paste(
            around,
            vec![formats::TEXT.to_owned()],
            move |paste: ClipItem| {
                let text = paste.as_text().unwrap_or_default().to_string();
                heard.update(|heard| heard.push(text));
            },
        );
        view! {
            <Frame @node_ref=&around>
                <styled::List spacing=styled::Space::Md>
                    <styled::Button label="Paste" @test_id="paste" on_click={|| request_paste()} />
                    <styled::Button label="Other" @test_id="other" />
                </styled::List>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (button, other) = (harness.find("paste"), harness.find("other"));
    let asks = harness.center(button);
    let paste = |text: &str| vec![Input::Paste(ClipItem::text(text))];

    harness.touch(TouchPhase::Start, asks);
    let asked = harness.touch(TouchPhase::End, asks);
    assert_eq!(asked.paste, Some(PasteRequest::Asked));
    harness.frame(paste("in place"));
    harness.click(asks);
    harness.document_mut().update_focus(Some(other));
    harness.frame(Vec::new());
    harness.frame(paste("late"));
    harness.frame(paste("asked by nobody here"));
    harness.click(asks);
    harness.click(harness.center(other));
    harness.frame(paste("late too"));
    harness.click(asks);
    harness.frame(paste(""));
    harness.click(harness.center(other));
    harness.frame(paste("of the keyboard's own"));
    let landed = ["in place", "asked by nobody here", "of the keyboard's own"];
    assert_eq!(heard.get_untracked(), landed);
}
