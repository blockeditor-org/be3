use super::*;

/// A copy handed on whole waits for each representation rendered only on request, keeps the
/// clip's order and leaves off one that renders as nothing; one still rendering when something
/// else is copied is handed on no more.
#[test]
fn a_copy_is_handed_on_once_every_representation_is_rendered() {
    let waiting: Rc<RefCell<Vec<RenderAnswer>>> = Rc::default();
    let copied: Rc<RefCell<Vec<Vec<ClipItem>>>> = Rc::default();
    let copy = |text: &str| {
        let (held, into) = (Rc::clone(&waiting), Rc::clone(&copied));
        Clip::text(text)
            .with_lazy(formats::HTML, move |answer| held.borrow_mut().push(answer))
            .with_lazy(formats::PNG, |answer| answer(None))
            .rendered_latest(move |items| into.borrow_mut().push(items));
    };
    copy("first");
    copy("second");
    assert!(copied.borrow().is_empty(), "the html is still rendering");

    for answer in waiting.take() {
        answer(Some(ClipBody::from(b"<b>rich</b>".to_vec())));
    }
    assert_eq!(
        *copied.borrow(),
        [vec![
            ClipItem::text("second"),
            ClipItem::new(formats::HTML, b"<b>rich</b>".to_vec()),
        ]]
    );
}
