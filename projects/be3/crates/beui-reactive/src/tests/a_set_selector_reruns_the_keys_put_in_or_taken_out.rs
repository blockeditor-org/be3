use super::*;
use be_lib_stable_hash::HashSet;

#[test]
fn a_set_selector_reruns_the_keys_put_in_or_taken_out() {
    let _root = RootScope::new();
    let selected = create_signal(HashSet::from_iter([0usize, 1]));
    let runs = Rc::new(RefCell::new(Vec::new()));
    let selector = create_set_selector(move || selected.get());
    for index in 0..4 {
        let runs = runs.clone();
        create_effect(move || {
            let selected = selector.is_selected(&index);
            runs.borrow_mut().push((index, selected));
        });
    }
    flush();
    let changed = |now: &[usize]| {
        runs.borrow_mut().clear();
        selected.set(now.iter().copied().collect());
        flush();
        let mut runs = runs.borrow().clone();
        runs.sort_unstable();
        runs
    };
    assert_eq!(changed(&[1, 2]), [(0, false), (2, true)]);
    assert_eq!(changed(&[1, 2]), []);
    assert_eq!(changed(&[]), [(1, false), (2, false)]);
}
