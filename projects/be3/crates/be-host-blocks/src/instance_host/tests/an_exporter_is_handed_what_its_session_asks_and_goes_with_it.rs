use std::cell::Cell;
use std::rc::Rc;

use be_block_graph::BlockParent;
use be_sdk_api::ops::guest::{Executor, spawn, with_parent};
use be_sdk_api::shell::guest as shell;
use be_sdk_api::shell_types::EditorEvent;
use be_wasm_sandbox_api::held::guest::Held;

use crate::artifacts::{ArtifactSession, Artifacts, set_artifact};

use super::*;

fn manifest() -> Arc<be_sdk_manifest::AppManifest> {
    Arc::new(be_sdk_manifest::AppManifest {
        identity: be_sdk_api::AppIdentity {
            id: "be3.chart".to_owned(),
            name: "Chart".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "chart.wasm".to_owned(),
        network: Vec::new(),
        extensions: Vec::new(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        commands: None,
    })
}

/// A listed block the account edits that says it is an artifact.
fn artifact() -> Uuid {
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        Uuid::from_u128(2),
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Chart"),
        None,
        false,
    );
    set_artifact(
        block,
        Some(be_block_content::Artifact {
            source: be_block_model::BlockRef(Uuid::from_u128(4)),
            source_type: Uuid::from_u128(5),
            exporter: "png".to_owned(),
            settings: Vec::new(),
            rest: Default::default(),
        }),
    );
    be_host_stack::wait_until("the artifact is listed", |_| {
        crate::artifacts::artifact_of(block).map(|_| ())
    });
    block
}

/// An exporter's app: each time its editor is asked to make its artifact again it counts in
/// `remade`, and answers that it did.
fn exporter_app(remade: Rc<Cell<usize>>) -> Executor {
    let app = Executor::new(Box::new(|_, _| {
        panic!("the stack asks its editors nothing")
    }));
    app.enter(|| {
        spawn(async move {
            let held = Held::new("editor".to_owned());
            let editor = held.op();
            let mut watch = with_parent(editor, shell::editor_events);
            while let Some(events) = watch.recv().await {
                for event in events {
                    if let EditorEvent::RegenerateArtifact(settings) = event {
                        remade.set(remade.get() + 1);
                        let done =
                            with_parent(editor, || shell::artifact_regenerated(settings, Ok(())));
                        let _ = done.await;
                    }
                }
            }
        });
    });
    app
}

/// The instance as it serves its artifacts' exporters (`serve_exporters`), with the root's
/// instance 9 running the exporters' app.
struct Instance {
    artifacts: Artifacts<InstanceArtifact>,
    headless: Headless,
    served: be_lib_stable_hash::HashMap<u64, ServedApp<InstanceHost>>,
    app: Executor,
    remade: Rc<Cell<usize>>,
}

impl Instance {
    fn new() -> Self {
        let remade = Rc::default();
        Self {
            app: exporter_app(Rc::clone(&remade)),
            remade,
            artifacts: Artifacts::default(),
            headless: Headless::default(),
            served: be_lib_stable_hash::HashMap::default(),
        }
    }

    /// An editor of the root's instance 9 watches `block`, whose session's exporter is `key`.
    fn watch(&mut self, watcher: u64, block: Uuid, key: u64) {
        self.artifacts.hear([(
            ("be3.text".to_owned(), EditorInstanceId(watcher)),
            vec![block],
        )]);
        let exporter = Exporter {
            editor: Uuid::from_u128(3),
            block: EditorBlock {
                id: block,
                block_type: Uuid::from_u128(2),
                view_block: None,
            },
            source: Uuid::from_u128(4),
            exporter: "png".to_owned(),
            data: Vec::new(),
        };
        self.artifacts
            .put_session(block, InstanceArtifact::new(key, manifest(), exporter));
    }

    fn serve(&mut self) {
        serve_exporters(&mut self.artifacts, &mut self.headless, &mut self.served);
    }

    /// The root opens the exporter `key` in its instance 9.
    fn open(&mut self, key: u64) {
        self.headless
            .open(&mut self.served, 9, key, Device::default(), |app| {
                ServedApp::with_host(
                    app,
                    InstanceHost::new(
                        0,
                        Raised::default(),
                        Hosting::default(),
                        Default::default(),
                        Default::default(),
                    ),
                )
            })
            .expect("the root opens it");
    }

    fn running(&self, key: u64) -> bool {
        self.served
            .get(&9)
            .is_some_and(|app| app.serves(EditorInstanceId(key)))
    }

    /// Passes frames between the app and the editor 7 the stack serves it until nothing moves:
    /// how often the app was asked to make an artifact again since the last time.
    fn asked(&mut self) -> usize {
        let served = self.served.get_mut(&9).expect("the app is served");
        loop {
            let frames = served.step();
            let answered = !frames.is_empty();
            let mut sent = Vec::new();
            self.app
                .step(
                    frames.into_iter().flat_map(|(_, frames)| frames).collect(),
                    &mut sent,
                )
                .expect("the host's frames decode");
            if !answered && sent.is_empty() {
                return self.remade.take();
            }
            served
                .receive(EditorInstanceId(7), sent)
                .expect("the app keeps the protocol");
        }
    }
}

/// Each artifact's exporter is wanted while its session is: making it again, asked before the
/// exporter opened, reaches it once it does; and it is let go of, closed where it runs, once its
/// watcher closes or its artifact is unlinked.
#[test]
fn an_exporter_is_handed_what_its_session_asks_and_goes_with_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (closing, unlinked) = (artifact(), artifact());

    let mut instance = Instance::new();
    instance.watch(1, closing, 7);
    instance
        .artifacts
        .session_mut(closing)
        .expect("its session")
        .regenerate(b"");
    instance.serve();
    assert_eq!(
        instance.headless.listed().len(),
        1,
        "its exporter is wanted"
    );
    instance.open(7);
    assert_eq!(instance.asked(), 0);
    instance.serve();
    assert_eq!(
        instance.asked(),
        1,
        "making it again, asked before its exporter opened, is handed on once it did"
    );
    instance.serve();
    assert_eq!(instance.asked(), 0, "and handed on once");

    instance
        .artifacts
        .closed(("be3.text".to_owned(), EditorInstanceId(1)));
    instance.serve();
    assert!(instance.headless.listed().is_empty(), "its watcher closed");
    assert!(!instance.running(7), "closed where it ran");

    instance.watch(2, unlinked, 8);
    instance.serve();
    instance.open(8);
    assert!(instance.running(8));
    instance.artifacts.unlink(unlinked);
    be_host_stack::wait_until("it is unlinked", |_| {
        crate::artifacts::artifact_of(unlinked)
            .is_none()
            .then_some(())
    });
    let polled = instance.artifacts.poll(
        &ArtifactCx {
            headless: &instance.headless,
            served: &instance.served,
        },
        |_, _| Err("nothing starts".to_owned()),
    );
    assert_eq!(polled.unlinked, [unlinked]);
    instance.serve();
    assert!(
        instance.headless.listed().is_empty(),
        "its artifact was unlinked"
    );
    assert!(!instance.running(8), "closed where it ran");
}
