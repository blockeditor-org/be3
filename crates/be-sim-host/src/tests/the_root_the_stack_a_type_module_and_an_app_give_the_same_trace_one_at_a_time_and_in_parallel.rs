use super::*;

/// What the stack's instance starts with when be-host hands it the bundle's apps
/// (`host.stack-start`): their manifests, whose types may be type modules.
fn staged_start() -> be_wasm_root_api::StartConfig {
    let (build, apps) = be_host_stack::types::staged_for_instance();
    be_wasm_root_api::StartConfig {
        dev_workspace: None,
        device: be_wasm_root_api::DeviceClass::Desktop,
        apps,
        build,
        utc_offset: 0,
        desktop: false,
        device_name: "Desktop".to_owned(),
    }
}

/// Under the test host the root steps inline while the stack's instance, the type module it
/// spawns and the triangle the root embeds step in rounds. Handed the bundle's apps, the
/// instance opens the session it makes for the organization, a view block, whose type is the
/// workspace app's type module, which it spawns to hold the replica. Whether a round runs its
/// steps one at a time or all at once, the root says what it says in the same frames and the
/// rounds' whole trace is the same, the stack's and the type module's steps in it.
#[test]
fn the_root_the_stack_a_type_module_and_an_app_give_the_same_trace_one_at_a_time_and_in_parallel() {
    let trace = |run| {
        let (host, frames) = stack_started(Setup {
            run,
            stack_start: Some(staged_start()),
            ..Setup::default()
        });
        (frames, host.seams().trace())
    };
    let (frames, one_at_a_time) = trace(Run::OneAtATime);
    let stepped = |guest: &str| one_at_a_time.iter().any(|stepped| stepped.guest == guest);
    assert!(
        stepped(be_sdk_root::stack::STAGED_APP),
        "the stack's instance stepped in the rounds"
    );
    assert!(
        stepped(WORKSPACE),
        "the type module the stack spawned for the session's view block stepped in them too"
    );
    for _ in 0..3 {
        assert_eq!(
            trace(Run::Parallel),
            (frames, one_at_a_time.clone()),
            "in parallel, the same frames and trace"
        );
    }
}

/// The workspace app, whose types (the view among them) its type module holds; it declares no
/// host components, so the root runs none of its editors here: what steps of it is its type
/// module.
const WORKSPACE: &str = "be3.workspace-ui";
