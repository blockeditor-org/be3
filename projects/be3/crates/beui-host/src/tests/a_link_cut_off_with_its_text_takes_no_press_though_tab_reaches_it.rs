use super::*;

#[test]
fn a_link_cut_off_with_its_text_takes_no_press_though_tab_reaches_it() {
    let _root = crate::reactive::RootScope::new();
    let followed = create_signal(0);
    let document = build_node(move || {
        view! {
            <styled::Frame width=styled::Size::Custom(200.0)>
                <styled::Text
                    overflow={crate::Overflow::Wrap {
                        at: crate::WrapAt::Words,
                        max_lines: Some(1),
                    }}
                >
                    "One line of words, and then some more before "
                    <styled::Span on_press={move || followed.update(|followed| *followed += 1)}>
                        "the link"
                    </styled::Span>
                </styled::Text>
            </styled::Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    for x in 0..20 {
        for y in 0..8 {
            harness.click(pos2(x as f32 * 10.0, y as f32 * 8.0));
        }
    }
    for x in 0..50 {
        harness.touch(TouchPhase::Start, pos2(x as f32 * 4.0, 8.0));
        harness.touch(TouchPhase::End, pos2(x as f32 * 4.0, 8.0));
    }
    assert_eq!(followed.get_untracked(), 0, "no press reaches it");
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        followed.get_untracked(),
        1,
        "the keyboard does, as in a browser"
    );
}
