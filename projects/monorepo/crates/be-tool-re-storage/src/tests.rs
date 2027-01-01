use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

use prost::Message as _;
use tokio::net::TcpListener;
use tonic::transport::Channel;

use crate::{
    index::Time,
    key::Key,
    proto::{google::bytestream, re},
    store::{Clock, Config, Store},
};

mod a_relay_gets_results_with_their_trees_and_preloads_what_builds_asked_for;
mod a_restart_keeps_every_blob_and_result;
mod a_result_answers_until_an_output_is_evicted;
mod a_result_naming_a_blob_not_held_is_refused;
mod a_tunnel_carries_a_stream_across_posts_and_gets_that_end;
mod a_tunnel_multiplexes_http2_calls;
mod a_write_that_broke_off_goes_on_from_where_it_got_to;
mod blobs_go_in_and_out_by_batch_and_by_stream;
mod blobs_used_inside_the_window_are_kept_until_nothing_older_is_left;
mod dropping_a_current_version_makes_the_next_newest_current;
mod execute_goes_to_the_scheduler_with_the_request_metadata;
mod large_blobs_are_kept_compressed_on_disk;
mod replaced_versions_go_first_then_unnamed_blobs_then_current_ones_then_stable_ones;
mod slots_ignore_the_hashes_in_output_paths;
mod too_many_blobs_drop_the_unnamed_ones_first;
mod what_find_missing_blobs_says_is_held_can_be_read;

/// A directory of its own, removed with it.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "re-storage-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a temporary directory");
        TempDir(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A clock a test moves.
#[derive(Clone)]
struct TestClock(Arc<AtomicU64>);

impl TestClock {
    fn new(now: Time) -> TestClock {
        TestClock(Arc::new(AtomicU64::new(now)))
    }

    fn set(&self, now: Time) {
        self.0.store(now, Relaxed);
    }
}

impl Clock for TestClock {
    fn now(&self) -> Time {
        self.0.load(Relaxed)
    }
}

fn open(dir: &Path, clock: &TestClock, max_bytes: u64, window: u64) -> Arc<Store> {
    Arc::new(
        Store::open(
            Config {
                dir: dir.to_owned(),
                max_bytes,
                max_blobs: usize::MAX,
                keep_versions: 2,
                window,
                stable_paths: vec!["third-party/".to_owned()],
            },
            Box::new(clock.clone()),
        )
        .expect("the store opens"),
    )
}

/// Serves `store` on a port of its own, passing executions to `scheduler`, and connects to it.
async fn serve(store: Arc<Store>, scheduler: Option<String>) -> Channel {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("its address");
    tokio::spawn(crate::server::serve(listener, store, scheduler));
    Channel::from_shared(format!("http://{address}"))
        .expect("an address")
        .connect()
        .await
        .expect("the server answers")
}

fn cas(
    channel: &Channel,
) -> re::content_addressable_storage_client::ContentAddressableStorageClient<Channel> {
    re::content_addressable_storage_client::ContentAddressableStorageClient::new(channel.clone())
}

fn action_cache(channel: &Channel) -> re::action_cache_client::ActionCacheClient<Channel> {
    re::action_cache_client::ActionCacheClient::new(channel.clone())
}

fn byte_stream(channel: &Channel) -> bytestream::byte_stream_client::ByteStreamClient<Channel> {
    bytestream::byte_stream_client::ByteStreamClient::new(channel.clone())
}

/// A key whose hash says `name`: enough for the index, which never reads what it names.
fn named(name: u8, size: u64) -> Key {
    Key {
        hash: [name; 32],
        size,
    }
}

/// Stores `data` through the store, returning its key.
async fn put(store: &Store, data: &[u8]) -> Key {
    let key = Key::of(data);
    store.write(key, data).await.expect("the blob is stored");
    key
}

/// A result whose one output file is `output`.
fn result_with(output: Key) -> re::ActionResult {
    re::ActionResult {
        output_files: vec![re::OutputFile {
            path: "out".to_owned(),
            digest: Some(output.digest()),
            ..Default::default()
        }],
        exit_code: 0,
        ..Default::default()
    }
}

/// Stores an Action whose Command runs `arguments`, returning the Action's key.
async fn action(store: &Store, arguments: &[&str]) -> Key {
    let command = re::Command {
        arguments: arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect(),
        ..Default::default()
    };
    let command = put(store, &command.encode_to_vec()).await;
    let action = re::Action {
        command_digest: Some(command.digest()),
        input_root_digest: Some(Key::of(&[]).digest()),
        ..Default::default()
    };
    put(store, &action.encode_to_vec()).await
}
