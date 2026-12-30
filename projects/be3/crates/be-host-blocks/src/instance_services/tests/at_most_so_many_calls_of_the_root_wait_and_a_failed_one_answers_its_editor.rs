use std::cell::RefCell;
use std::rc::Rc;

use super::*;

/// The instance asks its root only as much as it lets wait (`take`'s limit, the calls of the
/// root not answered yet): the rest waits in the queue, oldest first, for a later step. A call
/// that failed answers the editor that asked alone, and frees its dialog for another.
#[test]
fn at_most_so_many_calls_of_the_root_wait_and_a_failed_one_answers_its_editor() {
    let services = Services::default();
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let hear = |editor: u64| {
        let heard = Rc::clone(&heard);
        Box::new(move |picked: StoredPick| heard.borrow_mut().push(format!("{editor} {picked:?}")))
    };
    for editor in 1..=3 {
        services.pick(
            EditorInstanceId(editor),
            FileFilter::default(),
            waits(),
            hear(editor),
        );
    }

    let first = services.take(2);
    let editors: Vec<u64> = first.iter().map(|(_, editor, _)| editor.0).collect();
    assert_eq!(editors, [1, 2], "the oldest, up to the limit");
    let rest = services.take(usize::MAX);
    assert_eq!(rest.len(), 1, "the rest waited for a later step");
    assert_eq!(rest[0].1, EditorInstanceId(3));

    services.fail(first[1].0, "the root answered Denied");
    assert_eq!(
        *heard.borrow(),
        ["2 Err(\"the root answered Denied\")"],
        "only the editor whose call failed hears"
    );
    services.pick(EditorInstanceId(2), FileFilter::default(), waits(), hear(2));
    assert_eq!(
        services.take(usize::MAX).len(),
        1,
        "its dialog is free again"
    );
}
