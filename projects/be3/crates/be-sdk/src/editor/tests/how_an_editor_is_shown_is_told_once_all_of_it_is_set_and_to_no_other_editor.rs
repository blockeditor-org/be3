use super::*;

#[test]
fn how_an_editor_is_shown_is_told_once_all_of_it_is_set_and_to_no_other_editor() {
    let host = Host::default();
    let block = Uuid::from_u128(8);
    let [editor, other] = [(); 2].map(|()| crate::testing::open(&host, block));
    let heard = Rc::<RefCell<Vec<(bool, bool)>>>::default();
    let hear = |editor: &OwnedEditor| {
        let (editable, presenting) = (editor.editable(), editor.presenting());
        let heard = Rc::clone(&heard);
        editor.editable().on_change(move || {
            heard
                .borrow_mut()
                .push((editable.current(), presenting.current()))
        })
    };
    let _heard = [hear(&editor), hear(&other)];

    let before = editor.editable().current();
    host.set_editable(!before);
    host.set_presenting(true);
    assert_eq!(heard.take(), [], "told in the editor's turn");
    Toolkit::of(*editor).begin_frame();
    assert_eq!(heard.take(), [(!before, true)]);
    Toolkit::of(*other).begin_frame();
    assert_eq!(heard.take(), [(!before, true)], "each in its own turn");
    Toolkit::of(*editor).begin_frame();
    assert_eq!(heard.take(), [], "what is as it was is not told");
}
