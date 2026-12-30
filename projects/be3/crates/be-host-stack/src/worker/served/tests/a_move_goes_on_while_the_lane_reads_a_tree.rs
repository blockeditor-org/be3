use super::*;

/// Copies in the lane, one waiting behind another, change nothing: what a container holds, and a
/// command that may reach a whole tree, wait for neither. A version command may be changing the
/// container itself.
#[test]
fn a_move_goes_on_while_the_lane_reads_a_tree() {
    let mut served = Served::default();
    let add = || Command::ChangeChild {
        block: Uuid::from_u128(1),
        content_type: Uuid::nil(),
        change: be_sdk_type_api::Change::Child(be_block_content::ChildChange::Add(
            Uuid::from_u128(2),
        )),
        reply: Reply::new(drop),
    };
    let export = || Command::Export {
        block: Uuid::from_u128(1),
        reply: Reply::new(drop),
    };
    served.in_lane.set(2);
    served.reading.set(2);
    let version = Command::Version {
        block: Uuid::from_u128(1),
        command: be_sdk_api::VersionCommand::Fork,
    };
    for command in [add(), export(), version, add()] {
        assert!(served.defer(command).is_some(), "it goes on");
    }

    served.in_lane.set(3);
    served.versions.set(1);
    assert!(served.defer(add()).is_none(), "it waits for the version");
    served.versions.set(0);
    assert_eq!(served.runnable().len(), 1);
}
