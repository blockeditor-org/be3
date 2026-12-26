use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn two_nodes_on_screen_with_one_test_id_are_an_error() {
    let document = build_node(|| {
        view! {
            <List spacing=0.0>
                <Frame @test_id="twin" height=10.0 />
                <Frame @test_id="twin" height=20.0 />
                <Frame @test_id="single" height=30.0 />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    assert!(harness.test_ids().rect("single").is_some());
    assert!(
        catch_unwind(AssertUnwindSafe(|| harness.test_ids().rect("twin"))).is_err(),
        "a painted id that names two nodes fails when asked for"
    );
    assert!(
        catch_unwind(AssertUnwindSafe(|| harness.document().find_test_id("twin"))).is_err(),
        "looking the id up in the document fails the same way"
    );
}
