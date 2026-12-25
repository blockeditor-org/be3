use super::*;

/// Two triangles in one instance of their app, one of which stops it whenever it is opened: the
/// other opens again in an instance of its own, and runs on as the first is given up on.
#[test]
fn a_triangle_that_keeps_stopping_leaves_the_one_beside_it_running() {
    let mut host = HostTest::start(Options::default());
    host.expect_stops();
    open_triangle(&mut host, "Kept");
    open_triangle(&mut host, "Stopping");
    host.run(&["settle"]);
    for _ in 0..3 {
        host.click("Image \"Triangle\"");
        host.key("1");
        host.run(&["settle"]);
    }
    host.wait("Triangle stopped 3 times showing this");
    host.click("Tab \"Kept\"");
    host.wait("Image \"Triangle\"");
    host.gone("Triangle stopped 3 times showing this");
    host.click("Tab \"Stopping\"");
    host.wait("Triangle stopped 3 times showing this");
    host.gone("Image \"Triangle\"");
    host.close();
}
