use super::*;
use be_sdk_api::DockMessage;

/// An editor that shows its dock itself lends its bars to the host. The host shows a bar once it
/// knows how large it is, so the editor says that before the host holds it, and goes on showing the
/// bar until then.
#[test]
fn a_bar_lent_to_the_host_is_declared_with_its_size_at_once() {
    let mut session = barred_session();
    let (main, request) = dock_screen(View::MAIN, 0, false);
    session.place(&[main], &[request]);
    session.frame(&[ViewId::MAIN]);
    let declared = dock_messages(&mut session)
        .into_iter()
        .find_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        })
        .expect("the editor declares the bar it lends");
    let [bar] = declared.bars.as_slice() else {
        panic!("it has one bar, not {:?}", declared.bars);
    };
    assert_eq!((bar.size.x, bar.size.y), (120.0, 24.0));
    assert!(!bar.vertical);
    let control = BAR.get().expect("the bar's body is built");
    assert!(!control.is_hosted(), "the editor still shows it");
}
