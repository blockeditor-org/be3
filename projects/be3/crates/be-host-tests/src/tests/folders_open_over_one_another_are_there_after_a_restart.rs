use super::*;

#[test]
fn folders_open_over_one_another_are_there_after_a_restart() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    for name in ["Outer", "Inner"] {
        makes_a_folder(&mut host, name);
        goes_into(&mut host, name);
    }
    host.synced();
    host.run(&["settle"]);
    host.restart();
    for name in ["Inner", "Outer"] {
        lists_what_is_in(&mut host, name);
        host.click("#dock.editors.back");
    }
    lists_what_is_in(&mut host, "My files");
    host.gone("#dock.editors.back");
    host.close();
}
