use std::path::PathBuf;

use be_block_content::{BlockContent, BlockMetadata};
use be_block_graph::BlockParent;
use be_host_stack::testing::{Harness, SignIn};
use be_type_example_counter::CounterContent;

use super::*;

mod be_hosts_a_block_while_no_other_device_does;
mod be_refuses_to_host_a_block_the_account_may_only_view;
mod be_says_it_waits_while_offline_and_stops_there;
mod be_says_why_a_host_component_failed;
mod be_starts_a_crashed_block_stack_again_unless_it_crashed_as_it_started;

/// A server, and a device of an account signed in to it.
struct Device {
    server: be_host_server::testing::Server,
    harness: Harness,
}

impl Device {
    fn start() -> Self {
        crate::tests::manifests();
        let server = be_host_server::testing::Server::start();
        let account = server.account("Counter");
        let harness = Harness::start(SignIn {
            url: server.url(),
            account: account.id,
            token: server.token(account.id),
            email: account.email,
        });
        harness.connect();
        Self {
            server: server,
            harness,
        }
    }

    /// Makes an empty block of `block_type`, which the server has once this answers.
    fn make(&self, block_type: Uuid) -> Uuid {
        be_host_stack::wait_until("knew the block type", |_| {
            be_host_stack::is_known(block_type).then_some(())
        });
        let block = Uuid::now_v7();
        be_host_stack::create(
            block,
            block_type,
            BlockParent::Root,
            BlockMetadata::default(),
            None,
            false,
        );
        be_host_stack::flush_and_send();
        block
    }

    /// The task of hosting `block`, as another device of the account.
    fn task(&self, block: Uuid, block_type: Uuid) -> HostTask {
        HostTask {
            server: self.harness.url().to_owned(),
            gateway: None,
            token: Password::from(self.harness.token().to_owned()),
            account: self.harness.account().into_bytes(),
            organization: self.harness.organization().into_bytes(),
            identity: Password::new(self.harness.identity().to_vec()),
            block: block.into_bytes(),
            block_type: block_type.into_bytes(),
        }
    }
}

/// A directory of its own for a host's data.
fn data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("be-hosting-{}", Uuid::new_v4().simple()))
}

/// A `Hosting` running on a thread of its own.
struct Hosted {
    stopper: Stopper,
    /// What it told.
    told: mpsc::Receiver<String>,
    ended: std::thread::JoinHandle<Result<(), String>>,
    directory: PathBuf,
}

impl Hosted {
    fn start(task: HostTask) -> Self {
        let directory = data_dir();
        let (started, starting) = mpsc::channel();
        let (tells, told) = mpsc::channel();
        let kept = directory.clone();
        let ended = std::thread::spawn(move || {
            let hosting = Hosting::start(&task, &kept).expect("be-root starts");
            started.send(hosting.stopper()).expect("the test waits");
            hosting.run(|said| {
                eprintln!("be: {said}");
                let _ = tells.send(said.to_owned());
            })
        });
        Self {
            stopper: starting.recv().expect("be-root starts"),
            told,
            ended,
            directory,
        }
    }

    /// Waits until it tells `said`.
    fn tells(&self, said: &str) {
        while self.told.recv().expect("it goes on hosting") != said {}
    }

    /// Waits until it ended, answering what it told since and how it ended.
    fn ends(self) -> (Vec<String>, Result<(), String>) {
        let told = self.told.iter().collect();
        let ended = self.ended.join().expect("the host ends");
        let _ = std::fs::remove_dir_all(&self.directory);
        (told, ended)
    }
}

/// Does `task` until it fails, answering why.
fn fails(task: HostTask) -> String {
    let (_, ended) = Hosted::start(task).ends();
    ended.expect_err("it hosts nothing")
}
