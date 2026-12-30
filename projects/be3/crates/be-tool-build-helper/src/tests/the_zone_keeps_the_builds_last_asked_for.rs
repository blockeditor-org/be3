use super::*;

use std::{
    io::{BufRead as _, BufReader, Write as _},
    time::{Duration, SystemTime},
};

use crate::host::Host;

/// A storage zone that lets everything be deleted, and says what was.
fn zone() -> (String, mpsc::Receiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (sender, deleted) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let mut head = Vec::new();
            loop {
                let mut line = String::new();
                stream.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                head.push(line);
            }
            let path = head[0].strip_prefix("DELETE ").unwrap();
            let path = path.split(' ').next().unwrap().to_owned();
            sender.send(path).unwrap();
            let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            stream.get_mut().write_all(answer).unwrap();
        }
    });
    (url, deleted)
}

#[test]
fn the_zone_keeps_the_builds_last_asked_for() {
    let state = std::env::temp_dir().join(format!("build-helper-kept-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(state.join("builds")).unwrap();
    let (zone, deleted) = zone();
    let host = Host {
        checkout: state.clone(),
        state: state.clone(),
        keystore: state.clone(),
        zone,
        storage: be_tool_storage::Storage::new(Some("key".to_owned())),
        max_buck_out: 0,
        git: Mutex::default(),
    };
    // The second is of the same tree as the newest, and the first is asked for again.
    let commit = |index: u64| format!("{index:040}");
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    for index in 0..23 {
        let sha256 = if index == 1 { 22 } else { index }.to_string();
        let path = state.join("builds").join(format!("{}.json", commit(index)));
        fs::write(
            &path,
            serde_json::to_vec(&Manifest { sha256, size: 1 }).unwrap(),
        )
        .unwrap();
        let file = fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(long_ago + Duration::from_secs(index))
            .unwrap();
    }
    assert!(host.published(&commit(0)).is_some());

    assert_eq!(host.prune(), Vec::<String>::new());

    let mut deleted: Vec<String> = deleted.try_iter().collect();
    deleted.sort();
    let builds = [1, 2, 3].map(|index| format!("/builds/{}.json", commit(index)));
    let files = [2, 3].map(|index| format!("/files/{index}"));
    assert_eq!(deleted, [builds.to_vec(), files.to_vec()].concat());
    assert!(host.published(&commit(0)).is_some());
    assert!(host.published(&commit(1)).is_none());

    fs::remove_dir_all(state).unwrap();
}
