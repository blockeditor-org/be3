use crate::artifacts::{ArtifactSession, ArtifactStatus};

use super::*;

/// An artifact's session in the instance wants its exporter run as a headless editor, listed as
/// one (`headless-role.exporter`) and opened as an artifact editor of its app; until it says
/// what it makes the session is starting, what it asks of the exporter (its settings, making it
/// again) waits to be handed on, the exporter's answer is its outcome, and a failed app fails
/// it. Making it again, asked again before it was handed on, is asked once, after any new
/// settings. Once the session goes its exporter is wanted no more.
#[test]
fn an_artifacts_exporter_is_a_headless_editor_its_session_asks_for() {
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
    let block = EditorBlock {
        id: Uuid::from_u128(1),
        block_type: Uuid::from_u128(2),
        view_block: None,
    };
    let exporter = Exporter {
        editor: Uuid::from_u128(3),
        block,
        source: Uuid::from_u128(4),
        exporter: "png".to_owned(),
        data: b"wide".to_vec(),
    };
    let mut session = InstanceArtifact::new(7, Arc::clone(&app), exporter);
    let mut headless = Headless::default();
    let mut served = be_lib_stable_hash::HashMap::default();
    session.want(&mut headless);
    assert_eq!(
        headless.listed(),
        [be_wasm_stack_api::HeadlessEditor {
            key: 7,
            app: "be3.chart".to_owned(),
            module: "chart.wasm".to_owned(),
            role: be_wasm_stack_api::HeadlessRole::Exporter {
                block: block.id.into_bytes(),
            },
        }]
    );

    let poll = |session: &mut InstanceArtifact,
                headless: &Headless,
                served: &be_lib_stable_hash::HashMap<u64, Forwarded<InstanceHost>>| {
        session.poll(&ArtifactCx { headless, served }, b"wide")
    };
    assert!(matches!(
        poll(&mut session, &headless, &served),
        ArtifactStatus::Starting
    ));
    let catalog = Arc::new(crate::serving::AppCatalog::of(&[]));
    let opened = headless
        .open(&mut served, 9, 7, Uuid::nil(), &catalog, |app| {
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
        })
        .expect("the root opens it");
    assert_eq!(opened.name, "Chart");
    assert!(
        matches!(
            poll(&mut session, &headless, &served),
            ArtifactStatus::Starting
        ),
        "until it says what it makes"
    );

    session.regenerate(b"tall");
    assert!(session.regenerating());
    assert_eq!(
        session.take_asked(),
        [
            Asked::Settings(b"wide".to_vec()),
            Asked::Regenerate(b"tall".to_vec())
        ],
        "its settings once, then making it again"
    );
    session.heard(Ok(()));
    assert!(!session.regenerating());
    assert_eq!(session.take_outcome(), Some(Ok(())));

    session.regenerate(b"tall");
    session.regenerate(b"narrow");
    let _ = poll(&mut session, &headless, &served);
    assert_eq!(
        session.take_asked(),
        [Asked::Regenerate(b"narrow".to_vec())],
        "asked twice before it was handed on, it is made again once; its settings, handed \
         on already, are not again"
    );
    session.regenerate(b"narrow");
    let _ = session.poll(
        &ArtifactCx {
            headless: &headless,
            served: &served,
        },
        b"square",
    );
    assert_eq!(
        session.take_asked(),
        [
            Asked::Settings(b"square".to_vec()),
            Asked::Regenerate(b"narrow".to_vec())
        ],
        "settings that changed go before making it again"
    );
    let at = |session: &mut InstanceArtifact, data: &[u8]| {
        let _ = session.poll(
            &ArtifactCx {
                headless: &headless,
                served: &served,
            },
            data,
        );
    };
    at(&mut session, b"round");
    at(&mut session, b"square");
    assert_eq!(
        session.take_asked(),
        [],
        "settings changed and back before they were handed on are not handed on"
    );
    at(&mut session, b"square");
    at(&mut session, b"square");
    assert_eq!(
        session.take_asked(),
        [],
        "nor are settings that did not change"
    );
    session.heard(Ok(()));
    let _ = session.take_outcome();

    headless.failed(7, "it broke".to_owned());
    assert!(matches!(
        poll(&mut session, &headless, &served),
        ArtifactStatus::Failed(_)
    ));
    headless.retain_exporters(&mut served, |_| false);
    assert!(headless.listed().is_empty());
}
