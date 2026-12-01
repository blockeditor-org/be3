use std::str::FromStr;

use be_block_content::{BlockContent, LiveEdit};
use be_host_base::host_state::HostStateStore;
use be_type_example_counter::{Counter, CounterContent};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::{
    OpError, Outcome,
    guest::{Executor, Serve},
};
use uuid::Uuid;

const HOST_STATE: &str = "/data/host.sqlite3";

pub struct HostStack {
    executor: Executor,
    /// A count asked for and not yet reached.
    counting: Option<Counting>,
    _waker: Waker,
}

impl Guest for HostStack {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            executor: Executor::new(Box::new(|_, _| {
                Serve::Done(Outcome::Err(OpError::Unsupported))
            })),
            counting: None,
            _waker: waker,
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        let (commands, frames): (Vec<_>, Vec<_>) = inbound
            .into_iter()
            .partition(|frame| frame.first().is_some_and(u8::is_ascii_lowercase));
        let mut reports = Vec::new();
        for command in commands {
            let command = String::from_utf8_lossy(&command).into_owned();
            let mut counting = self.counting;
            let report = self
                .executor
                .enter(|| run(&command, &mut counting))
                .unwrap_or_else(|why| Some(format!("failed {why}")));
            self.counting = counting;
            reports.extend(report);
        }
        self.executor.step(frames, outbound)?;
        if let Some(asked) = &mut self.counting {
            // The block is made and opened once the stack's worker knows the counter's type, as
            // a host waits for it (`is_known`) before it makes one.
            if let Some(by) = asked.by
                && be_host_stack::is_known(CounterContent::CONTENT_TYPE)
            {
                asked.by = None;
                self.executor.enter(|| count(asked.block, by));
            }
            if asked.by.is_none()
                && counted(asked.block) == Some(asked.to)
                && be_host_stack::status().unsaved == 0
            {
                reports.push(format!("counted {}", asked.to));
                self.counting = None;
            }
        }
        outbound.extend(reports.into_iter().map(String::into_bytes));
        Ok(Flow::Running)
    }
}

/// Runs `command`, answering its report now, or none for one reported later (a count, which
/// `counting` then holds).
fn run(command: &str, counting: &mut Option<Counting>) -> Result<Option<String>, String> {
    {
        let words: Vec<&str> = command.split(' ').collect();
        match words.as_slice() {
            ["keep", app] => {
                let (store, client) = host_state()?;
                store
                    .set_warm_apps(&[app.to_string()])
                    .map_err(|error| format!("{error:?}"))?;
                Ok(Some(format!("kept {client}")))
            }
            ["read"] => {
                let (store, client) = host_state()?;
                let apps = store.warm_apps().map_err(|error| format!("{error:?}"))?;
                Ok(Some(format!("read {client} {}", apps.join(","))))
            }
            ["start", organization] => {
                let organization = uuid(organization)?;
                be_host_stack::types::run_in_process(be_host_stack::types::InProcess {
                    sources: || {
                        vec![be_block_type_host::modules::in_process::<
                            be_type_example_counter::BlockTypes,
                        >("counter")]
                    },
                    knows: |content_type| content_type == CounterContent::CONTENT_TYPE,
                });
                be_host_stack::start(be_host_stack::Config {
                    local: true,
                    server_url: String::new(),
                    token: String::new(),
                    account: Uuid::from_u128(1),
                    organization,
                    identity: [7; 32],
                    display_name: "Guest".to_owned(),
                    email: "guest@example.com".to_owned(),
                    data_dir: "/data".into(),
                    clock: be_block_client::Clock::real(),
                });
                Ok(Some("started".to_owned()))
            }
            ["count", block, by, to] => {
                let block = uuid(block)?;
                let by: i64 = by.parse().map_err(|_| "not a number")?;
                let to: i64 = to.parse().map_err(|_| "not a number")?;
                *counting = Some(Counting {
                    block,
                    by: Some(by),
                    to,
                });
                Ok(None)
            }
            ["peek", block] => {
                let block = uuid(block)?;
                let status = be_host_stack::status();
                Ok(Some(format!(
                    "peek counted={:?} unsaved={} known={} error={:?} running={} wakes={} blocks={} local={} kind={} provided={} is_known={} node={}",
                    counted(block),
                    status.unsaved,
                    be_host_stack::content(block).is_some(),
                    status.error,
                    status.running,
                    status.wakes,
                    status.blocks,
                    status.local,
                    be_host_stack::kind_of(CounterContent::CONTENT_TYPE).is_some(),
                    be_host_stack::types::provided(CounterContent::CONTENT_TYPE),
                    be_host_stack::is_known(CounterContent::CONTENT_TYPE),
                    be_host_stack::node(block).is_some(),
                )))
            }
            _ => Err(format!("no command {command:?}")),
        }
    }
}

fn uuid(text: &str) -> Result<Uuid, String> {
    Uuid::from_str(text).map_err(|error| error.to_string())
}

fn host_state() -> Result<(HostStateStore, Uuid), String> {
    let store = HostStateStore::open(HOST_STATE).map_err(|error| format!("{error:?}"))?;
    let client = store.client_id().map_err(|error| format!("{error:?}"))?;
    Ok((store, client))
}

/// A count asked for: the block, what is left to add to it (none once added), and the count.
#[derive(Clone, Copy)]
struct Counting {
    block: Uuid,
    by: Option<i64>,
    to: i64,
}

/// Makes `block` if this device has no such block, opens it, and adds `by` to it.
fn count(block: Uuid, by: i64) {
    if be_host_stack::node(block).is_none() {
        be_host_stack::create(
            block,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named("Counted in a guest"),
            None,
            false,
        );
    }
    be_host_stack::open(block, CounterContent::CONTENT_TYPE);
    if by != 0 {
        be_host_stack::operate(block, CounterContent::encode_operation(&Counter::add(by)));
    }
}

/// What the stack's copy of the counter `block` counts.
fn counted(block: Uuid) -> Option<i64> {
    let content = be_host_stack::content(block)?;
    (content.content_type == CounterContent::CONTENT_TYPE)
        .then(|| CounterContent::decode(content.bytes()).ok())
        .flatten()
        .map(|counter| counter.root().value())
}

be_wasm_guest_abi::guest!(HostStack);
