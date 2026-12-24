use super::*;
use crate::WindowHandle;
use crate::primitives::Text;
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

#[test]
fn a_window_taken_into_the_main_one_is_laid_out_at_its_scale() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let own = create_signal(true);
    let document = build_node(move || {
        view! {
            <Window id={window} own_window={own} size={vec2(120.0, 80.0)}>|_: WindowHandle|
                <Frame padding=1.3>
                    <List direction=Direction::Horizontal spacing=0.0 align=Align::Start>
                        <Text @test_id="panel" color=Color32::WHITE>"Panel"</Text>
                    </List>
                </Frame>
            </Window>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let size = harness.rect(harness.find("panel")).size();
    harness.report_window(WindowReport::Scaled {
        window,
        pixels_per_point: 2.5,
    });
    harness.frame(Vec::new());
    let scaled = harness.rect(harness.find("panel"));
    assert_eq!(scaled.min, pos2(1.2, 1.2));
    assert_ne!(
        scaled.size(),
        size,
        "its text is rounded to its display's pixels"
    );

    own.set(false);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let taken = harness.rect(harness.find("panel"));
    assert_eq!(
        taken.size(),
        size,
        "what was measured for the other display's pixels is measured again for this one's"
    );
    assert_eq!(taken.min.x.fract(), 0.0);
}
