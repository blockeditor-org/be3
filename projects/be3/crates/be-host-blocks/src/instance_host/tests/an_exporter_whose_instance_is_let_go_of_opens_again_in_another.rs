use crate::artifacts::{ArtifactSession, ArtifactStatus};

use super::*;

/// An artifact's exporter whose root instance was let go of (it stopped, or the root reached
/// the stack anew) is still wanted while its artifact is watched: it is starting again, listed
/// under its key, and opens in the root's next instance, where its session polls it.
#[test]
fn an_exporter_whose_instance_is_let_go_of_opens_again_in_another() {
    let app = Arc::new(be_sdk_manifest::AppManifest {
        identity: be_sdk_descriptors::AppIdentity {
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
        root: false,
        stack: false,
    });
    let exporter = Exporter {
        editor: Uuid::from_u128(3),
        block: EditorBlock {
            id: Uuid::from_u128(1),
            block_type: Uuid::from_u128(2),
            view_block: None,
        },
        source: Uuid::from_u128(4),
        exporter: "png".to_owned(),
        data: Vec::new(),
    };
    let mut session = InstanceArtifact::new(7, Arc::clone(&app), exporter);
    let mut headless = Headless::default();
    let mut served = be_lib_stable_hash::HashMap::default();
    let catalog = Arc::new(crate::serving::AppCatalog::of(&[]));
    let make = |app: &be_sdk_manifest::AppManifest| {
        Forwarded::with_host(
            app,
            InstanceHost::new(
                0,
                Raised::default(),
                Hosting::default(),
                Default::default(),
                Default::default(),
            ),
        )
    };
    session.want(&mut headless);
    headless
        .open(&mut served, 9, 7, Uuid::nil(), &catalog, make)
        .expect("the root opens it");
    assert_eq!(headless.state(7), Some((Some(9), false)));

    // The root's instance goes, as `StackEditors::let_go` lets go of it.
    served.remove(&9);
    headless.let_go(9);
    assert_eq!(headless.state(7), Some((None, false)), "starting again");
    assert_eq!(headless.listed().len(), 1, "still wanted");
    assert!(matches!(
        session.poll(
            &ArtifactCx {
                headless: &headless,
                served: &served
            },
            b""
        ),
        ArtifactStatus::Starting
    ));

    headless
        .open(&mut served, 10, 7, Uuid::nil(), &catalog, make)
        .expect("the root opens it in its next instance");
    assert_eq!(headless.state(7), Some((Some(10), false)));
    assert!(
        served
            .get(&10)
            .is_some_and(|forwarded| forwarded.is_open(EditorInstanceId(7)))
    );
    headless.retain_exporters(&mut served, |_| false);
    assert!(headless.listed().is_empty());
    assert!(
        !served
            .get(&10)
            .is_some_and(|forwarded| forwarded.is_open(EditorInstanceId(7))),
        "closed where it runs now"
    );
}
