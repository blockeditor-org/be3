use super::*;

use std::{
    collections::HashMap,
    io::{BufRead as _, BufReader, Read as _},
    net::{TcpListener, TcpStream},
    sync::Arc,
};

mod a_cdn_that_refuses_is_not_said_to_lack_a_file;
mod a_failed_upload_is_named_and_keeps_its_file;
mod a_file_the_cdn_lacks_is_named_then_uploaded;
mod only_what_a_list_newly_pins_is_new;
mod the_sysroot_and_pdfium_lists_name_their_files;

/// A CDN and its storage zone on 127.0.0.1, one server for both, and a checkout whose cache holds
/// what is pinned, so nothing is asked of upstream.
struct Stand {
    url: String,
    checkout: PathBuf,
    held: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl Stand {
    /// One that answers `refused` for the files it is asked for under the SHA-256s that names.
    fn start(name: &str, refused: Vec<(String, u16)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let held = Arc::<Mutex<HashMap<String, Vec<u8>>>>::default();
        let kept = Arc::clone(&held);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                answer(stream.unwrap(), &refused, &kept);
            }
        });
        let checkout = std::env::temp_dir().join(format!("deps-{name}-{}", std::process::id()));
        std::fs::create_dir_all(cache(&checkout)).unwrap();
        std::fs::write(checkout.join(".deps-storage-key"), "test key\n").unwrap();
        Self {
            url,
            checkout,
            held,
        }
    }

    fn cdn(&self) -> Cdn<'_> {
        Cdn {
            url: &self.url,
            storage: &self.url,
        }
    }

    /// Pins `text` as `what`, held in the checkout's cache.
    fn pin(&self, what: &str, text: &str) -> Pinned {
        let pinned = pinned(what, text);
        std::fs::write(cache(&self.checkout).join(&pinned.sha256), text).unwrap();
        pinned
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.checkout);
    }
}

fn pinned(what: &str, text: &str) -> Pinned {
    let (sha256, size) = be_lib_sha256::sha256_read(text.as_bytes()).unwrap();
    Pinned {
        sha256,
        size,
        url: None,
        what: what.to_owned(),
    }
}

/// Answers one request: a `HEAD` by whether the file is held, and a `PUT` by holding it, when it
/// brings a key and its body's checksum.
fn answer(
    mut stream: TcpStream,
    refused: &[(String, u16)],
    held: &Mutex<HashMap<String, Vec<u8>>>,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut words = line.split_whitespace();
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        return;
    };
    let sha256 = path.trim_start_matches('/');
    let mut headers = HashMap::new();
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        let Some((name, value)) = header.trim_end().split_once(':') else {
            break;
        };
        headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
    let length = headers
        .get("content-length")
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let refusal = refused.iter().find(|(file, _)| file == sha256);
    let mut held = held.lock().unwrap();
    let status = match (method, refusal) {
        (_, Some((_, status))) => *status,
        ("HEAD", None) if held.contains_key(sha256) => 200,
        ("HEAD", None) => 404,
        ("PUT", None)
            if headers.contains_key("accesskey")
                && headers.get("checksum") == Some(&sha256.to_ascii_uppercase()) =>
        {
            held.insert(sha256.to_owned(), body);
            201
        }
        _ => 400,
    };
    write!(
        stream,
        "HTTP/1.1 {status} Stand\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
}
