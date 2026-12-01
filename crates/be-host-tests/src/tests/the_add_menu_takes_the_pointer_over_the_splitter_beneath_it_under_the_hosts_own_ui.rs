use super::*;

#[test]
fn the_add_menu_takes_the_pointer_over_the_splitter_beneath_it_under_the_hosts_own_ui() {
    let mut host = HostTest::start(Options {
        own_ui: true,
        ..Options::default()
    });
    the_add_menu_takes_the_pointer_over_the_splitter_beneath_it(&mut host);
    host.close();
}
