use super::*;

/// A guest's host that waits for some of the instances it serves waits for those and for the one
/// that serves them between the guest's passes, however busy another is (`Server::owes_guest`).
#[test]
fn an_instance_waited_on_among_others_is_owed_whatever_the_rest_do() {
    let mut server = idle_server();
    let sent = || stopped_served(vec![b"hello".to_vec()], false);
    server.instances.insert(1, stopped_served(Vec::new(), true));
    server.instances.insert(2, sent());
    assert!(server.owes_guest(None), "a wait for all counts each");
    assert!(server.owes_guest(Some(&[2])));
    assert!(!server.owes_guest(Some(&[1])), "2 is no one 1 waits for");
    let mut serving = sent();
    serving.between_passes = true;
    server.instances.insert(3, serving);
    assert!(server.owes_guest(Some(&[1])), "3 may answer 1");
}
