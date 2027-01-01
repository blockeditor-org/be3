use be_wasm_ops::{Carried, FrameHead, Frames, OpKind};
use be_wasm_sandbox_api::sandbox;

use crate::painting::{Instances, named};

/// A recording that goes on from a copy of its guest's memory keeps the calls the guest had open
/// without their arguments.
#[test]
fn an_instance_listens_by_a_call_open_as_its_recording_begins() {
    let (instance, next) = (7, 9);
    let open = FrameHead::Start {
        op: next,
        parent: Some(instance),
        method: named(sandbox::METHODS, "#instance.next").id,
        kind: OpKind::Standing,
    };
    let mut instances = Instances::default();
    assert_eq!(instances.sent(&open.frame(&Carried::default())), None);
    let told = instances.says(instance, Frames(Vec::new()));
    let told = told.expect("it listens");
    assert!(matches!(
        FrameHead::of(&told),
        Ok(FrameHead::Complete { op, error: None }) if op == next
    ));
}
