use super::*;
use be_sdk_api::ClipItem;

#[test]
fn a_paste_read_for_an_editor_reaches_it_only_while_it_has_the_keyboard() {
    let mut instances = placed();
    let screens = instances.next_screens(PASS).screens;
    instances.announce(screens);
    let focus = |instances: &mut Instances, focused: bool| {
        instances.forward(
            INSTANCE,
            REGION,
            &forwarded(vec![beui::Forwarded::Focus(focused)], None, true),
            &|_, _| beui::Aim::Own,
            &|_| None,
        );
    };

    assert_eq!(
        instances.paste_formats(INSTANCE),
        None,
        "nothing is read for an editor without the keyboard"
    );
    focus(&mut instances, true);
    let (screen, _) = instances
        .paste_formats(INSTANCE)
        .expect("a paste is read for the editor's view with the keyboard");
    assert_eq!(
        input_events(&instances.paste_into(INSTANCE, screen, ClipItem::text("pasted"))),
        [Input::Paste(ClipItem::text("pasted"))],
        "what the read brought reaches the view that still has the keyboard"
    );

    // The keyboard leaves before the read lands: what it brought reaches no view.
    focus(&mut instances, false);
    assert!(
        instances
            .paste_into(INSTANCE, screen, ClipItem::text("pasted"))
            .is_empty(),
        "a paste that lands after the keyboard left reaches nothing"
    );
}
