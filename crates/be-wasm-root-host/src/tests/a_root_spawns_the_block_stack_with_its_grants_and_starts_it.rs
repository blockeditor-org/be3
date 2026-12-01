use std::sync::mpsc;

use be_lib_ui_types::Modifiers;
use be_sdk_root_testing::STARTS_STACK;
use be_wasm_host::capabilities::{Net, Socket, SocketEvents};

use super::*;

/// A network that reaches nothing: the stack the test starts has a local account.
struct Unreachable;

impl Net for Unreachable {
    fn connect(
        &self,
        _: String,
        _: Vec<be_wasm_capabilities_api::net::Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        events(be_wasm_host::capabilities::SocketEvent::Opened(Err(
            "the test reaches no network".to_owned(),
        )));
        Box::new(Closed)
    }

    fn fetch(
        &self,
        _: be_wasm_capabilities_api::net::Request,
        done: Box<
            dyn FnOnce(
                    Result<
                        be_wasm_capabilities_api::net::Response,
                        be_wasm_capabilities_api::net::Failure,
                    >,
                ) + Send,
        >,
    ) {
        done(Err(be_wasm_capabilities_api::net::Failure::Failed(
            "the test reaches no network".to_owned(),
        )));
    }
}

struct Closed;

impl Socket for Closed {
    fn send(&mut self, _: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Err("the test reaches no network".to_owned()));
    }
}

/// A root built on be-sdk-root spawns the block stack's instance with its grants (a directory
/// of its own, timers, the network and the sandbox, as its host lets it give them) and starts
/// it for a local account through `be3:stack`, which keeps its objects in that directory.
#[test]
fn a_root_spawns_the_block_stack_with_its_grants_and_starts_it() {
    let files = std::env::temp_dir().join(format!("be-root-stack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&files);
    std::fs::create_dir_all(&files).expect("the host's directory is made");
    let mut root = embedding().with_capabilities(be_wasm_sandbox_host::Capabilities {
        net: Some(Arc::new(Unreachable)),
        files: Some(files.clone()),
        type_modules: Some(Arc::new(|app: &str| {
            Err(format!("{app} has no type module here"))
        })),
    });
    let (wake, woken) = mpsc::channel();
    root.on_wake(move || {
        let _ = wake.send(());
    });
    let mut time = 1;
    step(&mut root, time);
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(STARTS_STACK, Modifiers::NONE)),
    )
    .expect("the root takes input");

    let objects = files
        .join(be_sdk_root::stack::STACK_FILES)
        .join("be-objects");
    while !objects.is_dir() {
        time += 1;
        step(&mut root, time);
        if objects.is_dir() {
            break;
        }
        woken
            .recv_timeout(Duration::from_secs(60))
            .expect("the stack starts, keeping its objects in the directory granted it");
    }
    let _ = std::fs::remove_dir_all(&files);
}
