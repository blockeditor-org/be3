use super::*;

#[test]
fn a_copy_in_a_view_reaches_the_host() {
    let view = whole(40.0, 30.0);
    let mut copy = Some("copied".to_owned());
    let mut surface = launched(Windowed::empty().hooked(move |context| {
        if let Some(text) = copy.take() {
            context
                .requests()
                .copy(be_lib_window_system::clip::Clip::text(text));
        }
    }));
    one(&mut surface, &view);
    let copies: Vec<_> = view
        .editor
        .take_told()
        .into_iter()
        .filter_map(|message| match message {
            be_sdk_api::shell_types::ShellMessage::Copy(copied) => Some(copied.items),
            _ => None,
        })
        .collect();
    assert_eq!(copies, [vec![be_sdk_api::ClipItem::text("copied")]]);
}
