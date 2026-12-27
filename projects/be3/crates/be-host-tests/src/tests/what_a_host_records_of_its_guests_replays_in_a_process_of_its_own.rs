use std::path::{Path, PathBuf};

use be_host_recorder::{End, Header, Replay};

use super::*;

/// The directory of the recordings to replay, for the process that replays them.
const RECORDED: &str = "HOST_TEST_RECORDED";
const NAME: &str = "tests::what_a_host_records_of_its_guests_replays_in_a_process_of_its_own::what_a_host_records_of_its_guests_replays_in_a_process_of_its_own";

/// The staged module whose SHA-256 is `id`.
pub(super) fn staged_module(id: [u8; 32]) -> Vec<u8> {
    staged_modules()
        .into_iter()
        .filter_map(|path| std::fs::read(path).ok())
        .find(|bytes| be_wasm_dylink::sha256(bytes) == id)
        .expect("the module recorded is staged")
}

/// Every module the host stages, its libraries among them.
pub(super) fn staged_modules() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut directories = be_lib_build_id::bundle_directories().expect("the test names its bundle");
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("the bundle is readable") {
            let path = entry.expect("the bundle is readable").path();
            if path.is_dir() {
                directories.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "wasm")
            {
                found.push(path);
            }
        }
    }
    found
}

/// Replays `recording` to its end, and how many steps it had and how the last of them ended.
pub(super) fn replayed(recording: Vec<u8>) -> Result<(usize, Option<End>), String> {
    let module = staged_module(Header::read(recording.clone())?.module);
    let library =
        |identity: &str| be_host_shipped::read(&be_wasm_host::library_file_name(identity));
    let mut replay = Replay::load(recording, &module, library)?;
    let (mut steps, mut last) = (0, None);
    while let Some(step) = replay
        .step()
        .map_err(|why| format!("step {steps}: {why}"))?
    {
        steps += 1;
        last = Some(step.end);
    }
    Ok((steps, last))
}

fn replay_all(directory: &Path) {
    let mut replayed_apps = Vec::new();
    for entry in std::fs::read_dir(directory).expect("the recordings are there") {
        let path = entry.expect("the recordings are there").path();
        let recording = std::fs::read(&path).expect("a recording is readable");
        let bytes = recording.len();
        let name = Header::read(recording.clone()).expect("a header").name;
        let (steps, _) = replayed(recording).unwrap_or_else(|why| panic!("{name}: {why}"));
        println!("{name}: {steps} steps in {bytes} bytes");
        assert!(steps > 1, "{name} was recorded for {steps} steps");
        replayed_apps.push(name);
    }
    replayed_apps.sort();
    // Not the block stack, which is granted files and the network and holds the account's keys.
    assert_eq!(
        replayed_apps,
        ["be3.file-tree", "be3.text", "be3.workspace-ui", "root"]
    );
}

/// The root and an app typed in, scrolled and resized, drawn on a gpu: each step of each is what
/// it was in a process with no gpu, nor anything else of the host.
#[test]
fn what_a_host_records_of_its_guests_replays_in_a_process_of_its_own() {
    if let Some(directory) = std::env::var_os(RECORDED) {
        return replay_all(Path::new(&directory));
    }
    let mut host = HostTest::start(Options {
        gpu: true,
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let text = (1..=200).map(|line| format!("Line {line}\n"));
    host.run(&["clipboard", &text.collect::<String>()]);
    host.key("ctrl+v");
    host.type_text("Typed after it");
    host.run(&["scroll", "#text.surface", "-500"]);
    host.run(&["resize", "1300x600"]);
    host.run(&["settle"]);
    let recordings = host.recordings();
    host.close();

    let directory = std::env::temp_dir().join(format!("be3-recordings-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory for the recordings");
    for (index, (_, recording)) in recordings.iter().enumerate() {
        std::fs::write(directory.join(index.to_string()), recording).expect("a recording is kept");
    }
    let replay = std::process::Command::new(std::env::current_exe().expect("the tests' program"))
        .args(["--exact", NAME, "--nocapture"])
        .env(RECORDED, &directory)
        .output()
        .expect("the tests' program runs");
    let _ = std::fs::remove_dir_all(&directory);
    let said = String::from_utf8_lossy(&replay.stdout);
    println!("{said}");
    assert!(
        replay.status.success() && said.contains("1 passed"),
        "the recordings do not replay:\n{said}\n{}",
        String::from_utf8_lossy(&replay.stderr)
    );
}
