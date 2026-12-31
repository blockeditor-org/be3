use super::*;
use beui::styled;
use beui_inspector::{Inspector, InspectorTools, scale};

fn inspector(test: &DocumentTest) -> &Inspector {
    let tools = test.document().tools::<InspectorTools>();
    let inspector = tools.expect("the inspector is there").inspector.as_ref();
    inspector.expect("the inspector is open")
}

#[test]
fn the_responsive_bar_holds_its_fields_and_the_page_begins_below_it() {
    let document = build(|| {
        view! {
            <Root>
                <styled::Frame padding=styled::Space::Xl2>
                    <styled::Text>"The page"</styled::Text>
                </styled::Frame>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(1200.0, 700.0));
    test.frame(vec![
        Input::Modifiers(beui::Modifiers {
            ctrl: true,
            shift: true,
            ..beui::Modifiers::NONE
        }),
        Input::Key(beui::Keystroke {
            key: Some(beui::Key::M),
            pressed: true,
            ..Default::default()
        }),
        Input::Modifiers(beui::Modifiers::NONE),
    ]);
    test.settle();

    let screen = test
        .document()
        .shown_screen()
        .expect("a screen is simulated");
    let screen = screen.shown();
    for control in ["device", "width", "height", "zoom", "rotate", "close"] {
        let shown = inspector(&test)
            .toolbar_rect(&format!("inspector.responsive.{control}"))
            .expect("the control shows")
            .scaled(scale(test.context()));
        assert!(
            shown.top() >= 0.0 && shown.bottom() <= screen.top(),
            "{control} is in the bar: {shown:?} over {screen:?}"
        );
    }
    test.snapshot("responsive_bar");
}
