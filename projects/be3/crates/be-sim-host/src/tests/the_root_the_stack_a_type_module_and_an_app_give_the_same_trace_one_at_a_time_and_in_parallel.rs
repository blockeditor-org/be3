use super::*;

/// What the stack's instance starts with when be-host hands it the bundle's apps
/// (`host.stack-start`): their manifests, whose types may be type modules.
fn staged_start() -> be_wasm_root_api::StackStart {
    let (build, apps) = be_host_staged::staged_for_instance();
    be_wasm_root_api::StackStart {
        // A workspace of an account on this device.
        dev_workspace: Some(be_wasm_root_api::DevWorkspace {
            server: None,
            token: None,
        }),
        device: be_wasm_root_api::DeviceClass::Desktop,
        apps,
        build,
        utc_offset: 0,
        desktop: false,
        device_name: "Desktop".to_owned(),
    }
}

/// Frames the root is given to open its workspace.
const FRAMES: usize = 600;

/// Under the test host be-root steps inline while the stack's instance, the type module it
/// spawns and the apps the root embeds step in rounds. Handed the bundle's apps, the instance
/// opens the workspace's session, a view block, whose type is the workspace app's type module,
/// which it spawns to hold the replica, and the root the app's editor. Whether a round runs its
/// steps one at a time or all at once, the root shows the session in the same frame and the
/// rounds' whole trace is the same, every instance's steps in it.
#[test]
fn the_root_the_stack_a_type_module_and_an_app_give_the_same_trace_one_at_a_time_and_in_parallel() {
    let trace = |run| {
        let mut host = SimHost::root(
            ROOT,
            Setup {
                run,
                stack_start: Some(staged_start()),
                ..Setup::default()
            },
        )
        .expect("the root starts");
        let frames = (1..=FRAMES)
            .find(|_| shows_an_app(&host.frame().expect("the root draws")))
            .expect("the root shows its session's editor");
        (frames, host.seams().trace(), host.seams().rounds().sent())
    };
    let (frames, one_at_a_time, sent) = trace(Run::OneAtATime);
    let stepped = |guest: &str| one_at_a_time.iter().any(|stepped| stepped.guest == guest);
    assert!(
        stepped(be_wasm_stack_api::STAGED_APP),
        "the stack's instance stepped in the rounds"
    );
    // The workspace's type module and its editor go by the app's one name, so what each says
    // tells them apart: the type module answers of its replica, the editor asks of its host.
    let said = |methods: &[be_wasm_ops::Method]| {
        methods
            .iter()
            .any(|method| sent.contains_key(&(WORKSPACE.to_owned(), Some(method.id))))
    };
    assert!(
        said(be_sdk_type_api::replicas::METHODS),
        "the workspace's type module stepped in them"
    );
    assert!(
        said(be_sdk_api::host::METHODS),
        "and the workspace app's editor"
    );
    for _ in 0..3 {
        assert_eq!(
            trace(Run::Parallel),
            (frames, one_at_a_time.clone(), sent.clone()),
            "in parallel, the same frames and trace"
        );
    }
}

/// Whether `done` shows a screen of an app the root embeds.
fn shows_an_app(done: &be_wasm_root_api::FrameDone) -> bool {
    let layers = done
        .layers
        .as_deref()
        .expect("the root host fills in the layers");
    be_lib_layers::LayerList::decode(layers)
        .expect("the frame is a layer list")
        .windows
        .iter()
        .flat_map(|window| &window.layers)
        .any(|layer| layer.shown && matches!(layer.surface, be_lib_layers::Surface::Screen { .. }))
}

/// The workspace app, which shows the session and whose type module holds its block.
const WORKSPACE: &str = "be3.workspace-ui";
