use super::*;

/// What shows a dialog is tried in the asker's app first, then in the others in their order,
/// stopping at the first that shows it.
#[test]
fn a_shell_in_the_askers_app_is_tried_before_the_others() {
    let mut served: be_lib_stable_hash::HashMap<u64, (u64, bool)> =
        [(1, (1, true)), (2, (2, false)), (3, (3, true))]
            .into_iter()
            .collect();
    let try_from = |served: &mut be_lib_stable_hash::HashMap<u64, (u64, bool)>, first| {
        let mut tried = Vec::new();
        let shown = first_that(served, first, |shell: &mut (u64, bool)| {
            tried.push(shell.0);
            shell.1
        });
        (shown, tried)
    };
    assert_eq!(
        try_from(&mut served, Some(3)),
        (true, vec![3]),
        "the asker's app, which has a shell, alone"
    );
    assert_eq!(
        try_from(&mut served, Some(2)),
        (true, vec![2, 1]),
        "then the others, in their order"
    );
    served.values_mut().for_each(|shell| shell.1 = false);
    assert_eq!(
        try_from(&mut served, None),
        (false, vec![1, 2, 3]),
        "with no shell, none"
    );
}
