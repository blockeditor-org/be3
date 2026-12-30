use super::*;

use std::{
    io::{BufRead as _, BufReader, Write as _},
    time::{Duration, SystemTime},
};

/// A storage zone that lets everything be deleted, and says what was. It holds a manifest that names
/// `files/lost` under every other name.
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
            let mut words = head[0].split(' ');
            let (method, path) = (words.next().unwrap(), words.next().unwrap());
            if method == "DELETE" {
                sender.send(path.to_owned()).unwrap();
            }
            let sha256 = "lost".to_owned();
            let body = serde_json::to_string(&Manifest { sha256, size: 1 }).unwrap();
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
            );
            stream.get_mut().write_all(answer.as_bytes()).unwrap();
        }
    });
    (url, deleted)
}

#[test]
fn the_zone_keeps_the_builds_last_asked_for() {
    let (zone, deleted) = zone();
    let host = Host {
        zone,
        ..host("zone")
    };
    let builds = host.state.join("builds");
    fs::create_dir_all(&builds).unwrap();
    // The second is of the same tree as the newest, and the first is asked for again. The last two were
    // not wholly uploaded, and cannot be read.
    let commit = |index: u64| format!("{index:040}");
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    for index in 0..25 {
        let sha256 = if index == 1 { 22 } else { index };
        let kept = match index {
            24 => String::new(),
            _ => format!(
                r#"{{"sha256":"{sha256}","size":1,"published":{}}}"#,
                index < 23
            ),
        };
        let path = builds.join(format!("{}.json", commit(index)));
        fs::write(&path, kept).unwrap();
        let file = fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(long_ago + Duration::from_secs(index))
            .unwrap();
    }
    assert!(host.published(&commit(0)).is_some());
    assert!(host.published(&commit(23)).is_none());

    assert_eq!(host.prune(), Vec::<String>::new());

    let mut deleted: Vec<String> = deleted.try_iter().collect();
    deleted.sort();
    let manifests = [1, 2, 3, 23, 24].map(|index| format!("/builds/{}.json", commit(index)));
    let files = ["2", "23", "3", "lost"].map(|sha256| format!("/files/{sha256}"));
    assert_eq!(deleted, [manifests.to_vec(), files.to_vec()].concat());
    assert!(host.published(&commit(0)).is_some());
    assert!(host.published(&commit(1)).is_none());
    assert_eq!(fs::read_dir(&builds).unwrap().count(), 20);

    fs::remove_dir_all(directory(&host)).unwrap();
}
