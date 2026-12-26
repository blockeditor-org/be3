use std::cell::RefCell;
use std::rc::Rc;

use be_host_base::host_state::HostStateStore;
use be_lib_window_system::window::WindowSize;

use crate::host_platform::Platform;
use crate::root::RootShell;

/// A frame the core asks for as its frame has gone by comes, though nothing else asks for one:
/// ending the session at the root's word, it closes the programs' windows only in it.
#[test]
fn what_the_core_asks_another_frame_for_gets_one() {
    let core = Platform::new(HostStateStore::open(":memory:").expect("the host state opens"));
    let mut shell = RootShell::new("no root".to_owned(), core, Rc::default());
    // As one whose root was let go of, so none starts.
    shell.roots_started = 1;
    let size = WindowSize {
        size: beui::vec2(100.0, 100.0),
        scale: 1.0,
    };
    let mut host = crate::root::headless(shell, size, None, None, None);
    host.run_wanted_frames(10);

    // What the host did reaches whoever waits on it after the core's part of the frame.
    let heard = Rc::new(RefCell::new(0));
    let counted = Rc::clone(&heard);
    let (_mailbox, post) = be_host_base::host::mailbox(move |(): ()| {
        *counted.borrow_mut() += 1;
        be_host_base::host::request_repaint();
    });
    post.send(());

    assert_eq!(host.run_wanted_frames(10), 2);
    assert_eq!(*heard.borrow(), 1);
}
