use super::*;

#[test]
fn account_notices_show_once_and_stay_hidden_where_dismissed() {
    let added = "A passkey can now sign in to your account.";
    let removed = "Google can no longer sign in to your account.";
    let both = || vec![(9001, added.to_owned()), (9002, removed.to_owned())];
    let shown = |message: &str| -> Vec<u64> {
        notices::shown()
            .into_iter()
            .filter(|notice| notice.message == message)
            .map(|notice| notice.id)
            .collect()
    };
    show(both());
    // Read again, the same notices show once each.
    show(both());
    let [id] = shown(added)[..] else {
        panic!("one notice shows")
    };
    assert_eq!(shown(removed).len(), 1);
    // Dismissed here, the caller is told which to dismiss on the server.
    assert_eq!(dismiss(id), vec![9001]);
    // The server keeps it through its first week, but this device keeps it hidden.
    show(both());
    assert!(shown(added).is_empty());
    // One that says the same as another shows with it, until neither is listed.
    let same = |ids: &[u64]| ids.iter().map(|id| (*id, removed.to_owned())).collect();
    show(same(&[9002, 9003]));
    assert_eq!(shown(removed).len(), 1);
    show(same(&[9003]));
    assert_eq!(shown(removed).len(), 1);
    show(Vec::new());
    assert!(shown(removed).is_empty());
}
