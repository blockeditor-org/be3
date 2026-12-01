use super::*;

#[test]
fn the_add_menu_takes_the_pointer_over_the_splitter_beneath_it_under_the_root() {
    let mut host = HostTest::start(Options::default());
    the_add_menu_takes_the_pointer_over_the_splitter_beneath_it(&mut host);
    host.snapshot("the_add_menu_takes_the_pointer_over_the_splitter_beneath_it");
    host.close();
}
