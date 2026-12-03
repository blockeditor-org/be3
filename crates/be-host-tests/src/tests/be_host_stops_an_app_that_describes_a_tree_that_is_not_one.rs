use super::be_root_in_place_of_the_hosts_ui_stops_an_app_that_describes_a_tree_that_is_not_one::{
    BROKEN, break_triangle, open_triangle,
};
use super::*;

#[test]
fn be_host_stops_an_app_that_describes_a_tree_that_is_not_one() {
    // be-host's own UI refuses an app's update to its tree that AccessKit would reject where it
    // grafts it (be-host-runtime's `set_frame_reports`), and stops the app as it stops one that
    // panics, each kind in turn: the files' app beside it goes on describing itself.
    // A stopped app opens again only from its frame's Reload, so each kind has a host of its own.
    for (key, why) in BROKEN {
        let mut host = HostTest::start(Options {
            own_ui: true,
            ..Options::default()
        });
        open_triangle(&mut host, "Triangle 1");
        break_triangle(&mut host, key, why);
        host.wait("TreeItem \"Triangle 1\"");
        host.close();
    }
}
