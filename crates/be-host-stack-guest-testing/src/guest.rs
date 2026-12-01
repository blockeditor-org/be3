use be_host_base::host_state::HostStateStore;
use be_wasm_guest_abi::{Flow, Guest, Waker};

const HOST_STATE: &str = "/data/host.sqlite3";

pub struct HostStack;

impl Guest for HostStack {
    fn start(_: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self)
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        for command in inbound {
            let command = String::from_utf8_lossy(&command).into_owned();
            let report = run(&command).unwrap_or_else(|why| format!("failed {why}"));
            outbound.push(report.into_bytes());
        }
        Ok(Flow::Running)
    }
}

fn run(command: &str) -> Result<String, String> {
    let words: Vec<&str> = command.split(' ').collect();
    let store = HostStateStore::open(HOST_STATE).map_err(|error| format!("{error:?}"))?;
    let client = store.client_id().map_err(|error| format!("{error:?}"))?;
    match words.as_slice() {
        ["keep", app] => {
            store
                .set_warm_apps(&[app.to_string()])
                .map_err(|error| format!("{error:?}"))?;
            Ok(format!("kept {client}"))
        }
        ["read"] => {
            let apps = store.warm_apps().map_err(|error| format!("{error:?}"))?;
            Ok(format!("read {client} {}", apps.join(",")))
        }
        _ => Err(format!("no command {command:?}")),
    }
}

be_wasm_guest_abi::guest!(HostStack);
