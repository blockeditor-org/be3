use std::cell::Cell;
use std::rc::Rc;

use be_block_graph::{Access, BlockParent};

use super::*;

/// A session that only stands ready, counting how often it was made again.
#[derive(Default)]
struct Ready(Rc<Cell<u32>>);

impl ArtifactSession<()> for Ready {
    fn poll(&mut self, _: &(), _: &[u8]) -> ArtifactStatus {
        ArtifactStatus::Starting
    }

    fn regenerate(&mut self, _: &[u8]) {
        self.0.set(self.0.get() + 1);
    }

    fn take_outcome(&mut self) -> Option<Result<(), String>> {
        None
    }

    fn regenerating(&self) -> bool {
        false
    }
}

/// Makes a listed block the account edits, which says it is an artifact.
fn artifact(name: &str) -> Uuid {
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        Uuid::from_u128(0xa),
        BlockParent::Root,
        be_block_content::BlockMetadata::named(name),
        None,
        false,
    );
    set_artifact(
        block,
        Some(be_block_content::Artifact {
            source: be_block_model::BlockRef(Uuid::new_v4()),
            source_type: Uuid::from_u128(0xb),
            exporter: "png".to_owned(),
            settings: Vec::new(),
            rest: Default::default(),
        }),
    );
    be_host_stack::wait_until("the artifact is listed, editable", |_| {
        (artifact_of(block).is_some() && be_host_stack::access(block).can_edit()).then_some(())
    });
    block
}

/// Making an artifact again, changing its settings and unlinking it edit the block, so they
/// need edit access as the stack gives it, under any simulated (`simulate_access`); and an
/// editor watching a block the account may not read is told nothing of it, nor is anything
/// started for it, until it may.
#[test]
fn an_artifact_is_changed_and_watched_only_at_the_access_it_needs() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (kept, unlinked) = (artifact("Kept"), artifact("Unlinked"));
    assert!(
        !may_change(Uuid::new_v4()),
        "a block not listed is no one's to change"
    );

    let mut artifacts = Artifacts::<Ready>::default();
    be_host_stack::simulate_access(kept, Some(Access::View));
    assert!(!may_change(kept));
    artifacts.unlink(kept);
    artifacts.store_settings::<()>(kept, b"tall".to_vec());
    // Defines reach the stack in order: once this one shows, one sent before it would too.
    artifacts.unlink(unlinked);
    be_host_stack::wait_until("the editable one is unlinked", |_| {
        artifact_of(unlinked).is_none().then_some(())
    });
    assert_eq!(
        artifact_of(kept).map(|artifact| artifact.settings),
        Some(Vec::new()),
        "read-only, it is neither unlinked nor given new settings"
    );

    let remade = Rc::new(Cell::new(0));
    artifacts.put_session(kept, Ready(Rc::clone(&remade)));
    artifacts.regenerate::<()>(kept);
    artifacts.store_settings::<()>(kept, b"tall".to_vec());
    assert_eq!(remade.get(), 0, "read-only, it is not made again");
    be_host_stack::simulate_access(kept, None);
    artifacts.regenerate::<()>(kept);
    assert_eq!(remade.get(), 1, "editable, it is made again");
    artifacts.store_settings::<()>(kept, b"tall".to_vec());
    assert_eq!(remade.get(), 2, "and made again with new settings");
    be_host_stack::wait_until("its new settings are kept", |_| {
        (artifact_of(kept)?.settings == b"tall").then_some(())
    });
    artifacts.take_session(kept);

    be_host_stack::simulate_access(kept, Some(Access::KnowExists));
    artifacts.hear([(("be3.text".to_owned(), EditorInstanceId(1)), vec![kept])]);
    let mut started = 0;
    artifacts.poll(&(), |_, _| {
        started += 1;
        Ok(Ready::default())
    });
    assert_eq!(started, 0, "nothing starts for a block it may not read");
    assert!(artifacts.states().is_empty(), "nor is its state told");

    be_host_stack::simulate_access(kept, None);
    artifacts.poll(&(), |_, _| {
        started += 1;
        Ok(Ready::default())
    });
    assert_eq!((started, artifacts.states().len()), (1, 1), "once it may");
    be_host_stack::forget_simulated_access();
}
