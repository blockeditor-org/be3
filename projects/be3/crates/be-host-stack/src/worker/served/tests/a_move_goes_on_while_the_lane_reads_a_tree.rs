use super::*;

/// Copies in the lane, one waiting behind another, change nothing, so a change to what a container
/// holds waits for neither. A version command may be changing the container itself.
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
    let export = || {
        Command::Call(Call {
            ask: crate::calls::Ask::tree("export", Uuid::from_u128(1)),
            work: Box::new(|_| Box::pin(std::future::ready(None))),
        })
    };
    served.in_lane.set(2);
    for command in [add(), export(), add()] {
        assert!(served.defer(command).is_some(), "it goes on");
    }

    served.in_lane.set(3);
    served.versions.set(1);
    assert!(served.defer(add()).is_none(), "it waits for the version");
    served.versions.set(0);
    assert_eq!(served.runnable().len(), 1);
}
