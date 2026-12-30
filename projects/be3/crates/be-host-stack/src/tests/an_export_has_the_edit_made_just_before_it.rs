use super::*;

/// What is read of a block has every edit made before it was asked for.
#[test]
fn an_export_has_the_edit_made_just_before_it() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);

    add(block, 5);
    let exported = files::export(block);
    add(block, 1);
    let file = runtime().block_on(exported).expect("the block exports");

    let (copy, _) =
        import(&file.data, be_block_graph::BlockParent::Root, None).expect("the file imports");
    open(copy, CounterContent::CONTENT_TYPE);
    wait_for_count(copy, 5);
}
