use super::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

use be_sdk_beui::BlockHistory;
use beui::{Key, Modifiers};

#[test]
fn ctrl_z_in_a_text_field_is_left_to_the_field() {
    let block = Uuid::new_v4();
    let host = Host::default();
    host.set_editable(true);
    let mut test = BeuiTest::<ChildRoot>::with_view(open(&host, block), || {
        view! {
            <Root>
                <TextInput @test_id={"field"} value=String::new() label="Field" />
            </Root>
        }
    })
    .with_top_bar(false);
    test.set_histories([(
        block,
        BlockHistory {
            head: None,
            can_undo: true,
            can_redo: false,
            ..Default::default()
        },
    )]);
    test.run();
    test.click("field");

    test.key(Key::Z, Modifiers::CTRL);

    assert!(
        test.take_block_commands().is_empty(),
        "undo in a focused text field undoes the typing, not the block"
    );
}
