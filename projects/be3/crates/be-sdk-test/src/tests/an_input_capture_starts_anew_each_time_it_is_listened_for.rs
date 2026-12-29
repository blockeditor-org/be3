use be_sdk_api::InputCaptureWatch;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::styled::Root;

use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{CapturedChord, CapturedTrigger, InputCapture, keep};

use super::*;

struct CaptureRoot;

#[component]
impl BeuiRoot for CaptureRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Capture editor={editor} />
            </Root>
        }
    }
}

#[component]
fn Capture(editor: Editor) -> NodeId {
    let open = create_signal(false);
    let capture = create_signal(InputCapture::default());
    create_effect(move || {
        if open.get() {
            capture.set(InputCapture::default());
            keep(Desktop::of(editor).on_input_captured(move |seen| capture.set(seen)));
        }
    });
    let text = create_memo(move || {
        capture.with(|capture| format!("{:?} {}", capture.held, capture.chord.is_some()))
    });
    view! {
        <List spacing=Space::Sm>
            <Button
                label="Capture"
                @test_id={"capture.toggle"}
                on_click={move || open.update(|open| *open = !*open)}
            />
            <Text @test_id={"capture.seen"}>{text}</Text>
        </List>
    }
}

#[test]
fn an_input_capture_starts_anew_each_time_it_is_listened_for() {
    let mut test: BeuiTest<CaptureRoot> = BeuiTest::new(open(&Host::default(), Uuid::new_v4()));
    test.run();
    assert!(!test.watches::<InputCaptureWatch>(), "closed until asked");

    test.click("capture.toggle");
    assert!(test.watches::<InputCaptureWatch>());
    test.set_watched::<InputCaptureWatch>(&InputCapture {
        held: vec![29],
        chord: Some(CapturedChord {
            held: vec![29],
            trigger: CapturedTrigger::Source(46),
        }),
    });
    test.run();
    assert_eq!(test.label("capture.seen"), "[29] true");

    test.click("capture.toggle");
    assert!(
        !test.watches::<InputCaptureWatch>(),
        "closed once not asked"
    );
    assert_eq!(test.label("capture.seen"), "[29] true", "kept once closed");

    test.click("capture.toggle");
    assert!(test.watches::<InputCaptureWatch>(), "a new watch opens");
    assert_eq!(
        test.label("capture.seen"),
        "[] false",
        "a new watch hears nothing of the one before"
    );
}

test_editor!(CaptureRoot);
