use super::*;
use be_sdk_api::InteractionMode;

#[test]
fn a_preview_the_host_has_not_answered_yet_leaves_its_view_waiting() {
    let unheard = ChildState {
        placed: true,
        ..ChildState::default()
    };
    assert!(
        waits_for_picture(ChildMode::Preview, &unheard),
        "a preview the host said nothing of yet is waited for, though its default says Hosted"
    );
    assert!(
        waits_for_picture(ChildMode::Live, &unheard),
        "in a preview, which alone waits, it is one too"
    );
    assert!(!waits_for_picture(ChildMode::Hidden, &unheard));
    let pictured = ChildState {
        placed: true,
        interaction: Some(InteractionMode::Preview),
        preview: ChildPreview::Image(be_sdk_api::PreviewImage {
            image: 1,
            width: 2,
            height: 2,
        }),
        ..ChildState::default()
    };
    assert!(!waits_for_picture(ChildMode::Preview, &pictured));
    let waiting = ChildState {
        preview: ChildPreview::Waiting,
        ..pictured.clone()
    };
    assert!(waits_for_picture(ChildMode::Preview, &waiting));
    let labelled = ChildState {
        preview: ChildPreview::Label,
        ..pictured
    };
    assert!(!waits_for_picture(ChildMode::Preview, &labelled));
}
