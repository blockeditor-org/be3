use super::*;
use crate::create_binding;

/// A binding that reads a memo and then writes what the memo reads runs again, on its first run too,
/// before it is one of the memo's readers.
#[test]
fn a_binding_hears_a_memo_that_its_first_run_changed() {
    let _root = RootScope::new();
    let built = create_signal(false);
    let waits = create_memo(move || !built.get());
    let seen = Rc::new(RefCell::new(Vec::new()));
    create_binding({
        let seen = seen.clone();
        move || {
            let waits = waits.get();
            seen.borrow_mut().push(waits);
            if waits {
                built.set(true);
            }
        }
    });
    flush();
    assert_eq!(*seen.borrow(), vec![true, false]);
    built.set(false);
    flush();
    assert_eq!(
        *seen.borrow(),
        vec![true, false, true, false],
        "and hears it from then on"
    );
}
