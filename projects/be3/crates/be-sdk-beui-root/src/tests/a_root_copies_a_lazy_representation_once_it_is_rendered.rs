use super::*;

#[test]
fn a_root_copies_a_lazy_representation_once_it_is_rendered() {
    // A representation rendered only on request is rendered as the root copies, since the host
    // never asks the root back for one: the copy waits for it, keeps the clip's order, and
    // leaves off one that renders as nothing.
    let waiting: Rc<RefCell<Option<be_lib_window_system::clip::RenderAnswer>>> = Rc::default();
    let held = Rc::clone(&waiting);
    let clip = Clip::text("plain")
        .with_lazy(be_lib_ui_types::clipboard::formats::HTML, move |answer| {
            *held.borrow_mut() = Some(answer)
        })
        .with_lazy(be_lib_ui_types::clipboard::formats::PNG, |answer| {
            answer(None)
        });
    let copied: Rc<RefCell<Option<Vec<ClipItem>>>> = Rc::default();
    let into = Rc::clone(&copied);
    rendered_whole(clip, move |items| *into.borrow_mut() = Some(items));
    assert!(
        copied.borrow().is_none(),
        "nothing is copied while a representation is still rendering"
    );

    let answer = waiting
        .take()
        .expect("the lazy representation is asked to render");
    answer(Some(ClipBody::from(b"<b>rich</b>".to_vec())));
    let copied = copied
        .take()
        .expect("the copy goes once every representation rendered");
    let formats: Vec<&str> = copied.iter().map(|item| item.format.as_str()).collect();
    assert_eq!(formats, ["text/plain", "text/html"]);
    assert_eq!(&copied[1].data[..], b"<b>rich</b>");
}
