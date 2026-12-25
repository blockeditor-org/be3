use super::*;
use be_wasm_root_api::HostCommand;

/// What the root started with `arguments` on a device in a page at `origin`, if in one, asks of
/// its host.
fn refusal(arguments: &[&str], origin: Option<&str>) -> Vec<HostCommand> {
    let arguments = arguments.iter().map(|&argument| argument.to_owned());
    let mut root = embedding()
        .with_device(be_wasm_root_api::Device {
            origin: origin.map(str::to_owned),
            ..Default::default()
        })
        .with_arguments(arguments.collect(), None);
    step(&mut root, 1);
    root.take_host_commands()
}

/// A root started with an argument it does not know has its host stop, saying which, so a typo in
/// a script fails at once; a page's address may hold what is not for it.
#[test]
fn a_root_refuses_an_argument_it_does_not_know() {
    let refused = |why: &str| vec![HostCommand::Refuse(why.to_owned())];
    assert_eq!(
        refusal(&["--dev-workspace", "--bogus"], None),
        refused("unknown argument --bogus")
    );
    assert_eq!(
        refusal(&["--dev-workspace="], None),
        refused("--dev-workspace= names no server's address")
    );
    assert_eq!(refusal(&["--dev-workspace"], None), []);
    assert_eq!(
        refusal(&["--bogus", "--dev-workspace"], Some("http://localhost")),
        []
    );
}
