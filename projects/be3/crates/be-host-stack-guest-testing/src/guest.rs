use std::{cell::Cell, rc::Rc, str::FromStr};

use be_block_content::{BlockContent, LiveEdit};
use be_host_base::host_state::HostStateStore;
use be_host_stack::accounts::AccountStore;
use be_type_example_counter::{Counter, CounterContent};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::Executor;
use uuid::Uuid;

const HOST_STATE: &str = "/data/host.sqlite3";
const ACCOUNTS: &str = "/data/accounts.sqlite3";

/// A file in the granted directory that has the guest serve its core from `FakeCore`.
const FAKE_CORE: &str = "fake-core";

/// The page `FakeCore` asks to open for each command.
const FAKE_PAGE: &str = "https://example.com/sign-in";

/// The notice `FakeCore` shows for each command, with the report "what failed".
const FAKE_NOTICE: &str = "The fake core was asked.";

/// A core that hands over the secret asked of it on its next step, whatever it was asked, asks
/// to open a page for each command, and whose view never changes: what the instance answers
/// then, only a secret handed over or a page asked for wakes.
#[derive(Default)]
struct FakeCore {
    asked: Vec<u64>,
    pages: Vec<String>,
}

impl be_host_stack::instance::Core for FakeCore {
    fn view(&mut self) -> Option<be_wasm_stack_api::CoreView> {
        Some(be_wasm_stack_api::CoreView::default())
    }

    fn ask(&mut self, _: be_wasm_stack_api::CoreCommand) {
        self.pages.push(FAKE_PAGE.to_owned());
        be_host_base::notices::report_with(FAKE_NOTICE.to_owned(), "what failed".to_owned());
    }

    fn make_secret(
        &mut self,
        id: u64,
        _: be_wasm_stack_api::SecretCommand,
        _: &mut be_host_stack::instance::Answer<'_>,
    ) {
        self.asked.push(id);
    }

    fn step(&mut self, answer: &mut be_host_stack::instance::Answer<'_>) {
        for id in std::mem::take(&mut self.asked) {
            let code = be_wasm_password::Password::from("123456".to_owned());
            answer(id, Some(be_wasm_stack_api::CoreSecret::Code(code)));
        }
    }

    fn device(&self) -> Result<be_host_stack::Device, String> {
        Ok(be_host_stack::Device::default())
    }

    fn showing(&self) -> Option<Uuid> {
        None
    }

    fn session_editor(&self, _: Uuid) -> Option<Uuid> {
        None
    }

    fn ask_to_leave(&mut self, _: Uuid) {}

    fn sign_in_pages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pages)
    }

    fn dismiss_notice(&mut self, id: u64) {
        be_host_base::notices::dismiss(id);
    }

    fn start(&mut self, _: be_host_stack::instance::CoreStart) {}

    fn settings_layers(&self) -> Option<be_host_stack::instance::SettingsLayers> {
        None
    }

    fn make_display_layer(&mut self) {}

    fn leaves(&self) -> u64 {
        0
    }

    fn put_away(&mut self, _leaves: u64) {}

    fn stop(&mut self) {}

    fn unseal_push(&mut self, _: &[u8]) -> Option<be_host_stack::device_push::PushMessage> {
        None
    }

    fn first_showing(&mut self, _: &be_host_stack::device_push::PushMessage, _: i64) -> bool {
        true
    }

    fn open_offline(
        &mut self,
        _: &be_host_stack::device_push::PushMessage,
    ) -> be_host_stack::device_push::Shown {
        be_host_stack::device_push::Shown::generic()
    }

    fn keep_push_address(
        &mut self,
        _: Option<String>,
    ) -> Result<be_host_stack::device_push::Registration, String> {
        Ok(be_host_stack::device_push::Registration::Nothing)
    }

    fn note_push_address(&mut self, _: Option<String>) {}
}

/// The settings the device takes, counting how often they are stepped: once each time the stack's
/// instance counts all it is watched for.
struct CountedSettings {
    settings: be_host_core::instance::InstanceSettings,
    stepped: Rc<Cell<u64>>,
}

impl be_host_stack::instance::Settings for CountedSettings {
    fn hold(&mut self, layers: be_host_stack::instance::SettingsLayers) {
        self.settings.hold(layers);
    }

    fn lacks_display_layer(&self) -> bool {
        self.settings.lacks_display_layer()
    }

    fn change_displays(&mut self, change: be_wasm_host_types::DisplayChange) {
        self.settings.change_displays(change);
    }

    fn set_theme(&mut self, theme: Option<be_lib_ui_types::ThemeKind>) {
        self.settings.set_theme(theme);
    }

    fn step(&mut self) {
        self.stepped.set(self.stepped.get() + 1);
        self.settings.step();
    }

    fn take_resolved(&mut self) -> Option<be_wasm_stack_api::DeviceSettings> {
        self.settings.take_resolved()
    }
}

pub struct HostStack {
    executor: Executor,
    /// `be3:stack`, which it serves as the stack's instance does.
    stack: be_host_stack::instance::Stack,
    /// A count asked for and not yet reached.
    counting: Option<Counting>,
    /// How often the instance counted all it is watched for (`CountedSettings`).
    stepped: Rc<Cell<u64>>,
    /// How often it was stepped.
    steps: u64,
}

impl Guest for HostStack {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let stepped = Rc::new(Cell::new(0));
        let stack = be_host_stack::instance::Stack::new(
            be_host_blocks::stack_editors::StackEditors::default(),
            CountedSettings {
                settings: Default::default(),
                stepped: Rc::clone(&stepped),
            },
            Box::new(|data, background| {
                match std::path::Path::new(data).join(FAKE_CORE).exists() {
                    true => Ok(Box::new(FakeCore::default())),
                    false => be_host_core::instance::InstanceCore::open(data, background),
                }
            }),
        );
        let guest = Self {
            executor: stack.executor(move || waker.wake()),
            stack,
            counting: None,
            stepped,
            steps: 0,
        };
        Ok(guest)
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        self.steps += 1;
        let (commands, frames): (Vec<_>, Vec<_>) = inbound
            .into_iter()
            .partition(|frame| frame.first().is_some_and(u8::is_ascii_lowercase));
        let mut reports = Vec::new();
        for command in commands {
            let command = String::from_utf8_lossy(&command).into_owned();
            if command == "stepped" {
                reports.push(format!("stepped {}", self.stepped.get()));
                continue;
            }
            if command == "steps" {
                reports.push(format!("steps {}", self.steps));
                continue;
            }
            let mut counting = self.counting;
            let report = self
                .executor
                .enter(|| run(&command, &mut counting))
                .unwrap_or_else(|why| Some(format!("failed {why}")));
            self.counting = counting;
            reports.extend(report);
        }
        // A count the stack can make now is made before the calls that came with it (a stop),
        // as an editor's edit is.
        self.count();
        self.stack.step(&self.executor, frames, outbound)?;
        self.count();
        // A count reports once it reached what was asked; one that adds nothing, once the
        // block loaded, whatever it counts, so a test reading a count fails at once.
        if let Some(asked) = &self.counting
            && asked.by.is_none()
            && let Some(counted) = counted(asked.block)
            && (counted == asked.to || asked.reading)
            && be_host_stack::status().unsaved == 0
        {
            reports.push(format!("counted {counted}"));
            self.counting = None;
        }
        outbound.extend(reports.into_iter().map(String::into_bytes));
        Ok(Flow::Running)
    }
}

impl HostStack {
    /// Adds what the count asked for adds, once the stack has the counter's type from the apps it
    /// was handed (`provided`): its module starts as the block needs it. What the count sends goes
    /// out with the step its waker asks for.
    fn count(&mut self) {
        if let Some(asked) = &mut self.counting
            && let Some(by) = asked.by
            && be_host_stack::types::provided(CounterContent::CONTENT_TYPE)
        {
            asked.by = None;
            let block = asked.block;
            self.executor.enter(|| count(block, by));
        }
    }
}

/// Runs `command`, answering its report now, or none for one reported later (a count, which
/// `counting` then holds).
fn run(command: &str, counting: &mut Option<Counting>) -> Result<Option<String>, String> {
    {
        if let Some(manifest) = command.strip_prefix("apps ") {
            // The apps its host hands it, as a host hands them a stack it starts in a guest, with
            // a session tag for the app's type module.
            be_host_staged::adopt(vec![be_sdk_manifest::staged::StagedApp {
                id: "be3.counter".to_owned(),
                manifest: manifest.to_owned(),
            }]);
            return Ok(Some("adopted".to_owned()));
        }
        let words: Vec<&str> = command.split(' ').collect();
        match words.as_slice() {
            ["keep", app] => {
                let (store, client) = host_state()?;
                store
                    .set_warm_apps(&[app.to_string()])
                    .map_err(|error| format!("{error:?}"))?;
                Ok(Some(format!("kept {client}")))
            }
            // How often the stack heard each change of the app's (`be_host_stack::lifecycle`).
            ["lifecycle"] => {
                let [background, foreground, hurried, _] = be_host_stack::lifecycle_heard();
                Ok(Some(format!("heard {background} {foreground} {hurried}")))
            }
            ["read"] => {
                let (store, client) = host_state()?;
                let apps = store.warm_apps().map_err(|error| format!("{error:?}"))?;
                Ok(Some(format!("read {client} {}", apps.join(","))))
            }
            ["start", organization] => {
                start(uuid(organization)?);
                Ok(Some("started".to_owned()))
            }
            ["sign-in", organization, url, token, account, identity] => {
                be_host_stack::start(be_host_stack::Config {
                    local: false,
                    server_url: url.to_string(),
                    token: token.to_string(),
                    account: uuid(account)?,
                    identity: identity
                        .split(',')
                        .map(|byte| byte.parse().ok())
                        .collect::<Option<Vec<u8>>>()
                        .and_then(|bytes| bytes.try_into().ok())
                        .ok_or("no identity")?,
                    ..local(uuid(organization)?)
                });
                Ok(Some("started".to_owned()))
            }
            // Holds BLOCK, which the stack's worker sets about (its type module starts), and
            // starts the stack again before it is done.
            ["restart", organization, block] => {
                count(uuid(block)?, 0);
                start(uuid(organization)?);
                Ok(Some("restarted".to_owned()))
            }
            ["count", block, by, to] => {
                let block = uuid(block)?;
                let by: i64 = by.parse().map_err(|_| "not a number")?;
                let to: i64 = to.parse().map_err(|_| "not a number")?;
                *counting = Some(Counting {
                    block,
                    by: Some(by),
                    to,
                    reading: by == 0,
                });
                Ok(None)
            }
            // What the stack says it has yet to finish.
            ["busy"] => Ok(Some(format!(
                "busy {}",
                be_host_stack::busy(false).join(", ")
            ))),
            // The organization the stack runs in, or none.
            ["running"] => Ok(Some(format!(
                "running {}",
                be_host_stack::running_organization().map_or_else(
                    || "none".to_owned(),
                    |organization| organization.to_string()
                )
            ))),
            // How many blocks the root, or the editor EDITOR (its instance), asks the stack to
            // list.
            ["wanted", "root"] => Ok(Some(format!(
                "wanted {}",
                be_host_stack::wanted(be_host_stack::Owner::Root).len()
            ))),
            ["wanted", "editor", editor] => {
                let editor = editor.parse().map_err(|_| "not a number")?;
                Ok(Some(format!(
                    "wanted {}",
                    be_host_stack::wanted(be_host_stack::Owner::Editor(editor)).len()
                )))
            }
            _ => Err(format!("no command {command:?}")),
        }
    }
}

/// Starts a local account's stack in `organization`, on the directory granted.
fn start(organization: Uuid) {
    be_host_stack::start(local(organization));
}

fn local(organization: Uuid) -> be_host_stack::Config {
    be_host_stack::Config {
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
    }
}

fn uuid(text: &str) -> Result<Uuid, String> {
    Uuid::from_str(text).map_err(|error| error.to_string())
}

/// The host's own state, and this device's client id from the accounts kept beside it.
fn host_state() -> Result<(HostStateStore, Uuid), String> {
    let store = HostStateStore::open(HOST_STATE).map_err(|error| format!("{error:?}"))?;
    let accounts = AccountStore::open(ACCOUNTS).map_err(|error| format!("{error:?}"))?;
    let client = accounts.client_id().map_err(|error| format!("{error:?}"))?;
    Ok((store, client))
}

/// A count asked for: the block, what is left to add to it (none once added), the count, and
/// whether it only reads the block (it adds nothing).
#[derive(Clone, Copy)]
struct Counting {
    block: Uuid,
    by: Option<i64>,
    to: i64,
    reading: bool,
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
    // Held, as the host holds a block it reads itself: only a reader's replica hands its content
    // over (`open` alone opens one for editors).
    be_host_stack::hold(block, CounterContent::CONTENT_TYPE);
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
