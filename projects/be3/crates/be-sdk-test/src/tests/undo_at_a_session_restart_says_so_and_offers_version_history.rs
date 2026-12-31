use super::*;

use be_sdk_beui::{BlockCommand, BlockHistory};
use beui::{Key, Modifiers};

#[test]
fn undo_at_a_session_restart_says_so_and_offers_version_history() {
    let block = Uuid::new_v4();
    let restarted = [7; 32];
    let mut test = BeuiTest::<ChildRoot>::editing(block).with_top_bar(false);
    test.set_histories([(
        block,
        BlockHistory {
            restarted_at: Some(restarted),
            ..Default::default()
        },
    )]);
    test.run();
    assert!(
        test.menu_entry("editor.undo").enabled,
        "undo stays offered, to say why it stops"
    );

    test.key(Key::Z, Modifiers::CTRL);
    assert!(
        test.take_block_commands().is_empty(),
        "undo asked the host for a step past the restart"
    );
    let [notice] = &test.take_offers()[..] else {
        panic!("the host is asked to say so once");
    };
    assert_eq!(notice.message, "Can't undo past here");
    let offer = notice.offer.clone().expect("it offers something");
    assert_eq!(offer.label, "Version history");
    assert!(test.take_block_commands().is_empty(), "until it is taken");
    test.take_up_offer(offer.id);
    assert_eq!(
        test.take_block_commands(),
        [(block, BlockCommand::History(Some(restarted)))]
    );
}
