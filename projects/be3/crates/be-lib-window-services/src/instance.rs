//! A program that runs once: the first start holds a lock in a directory of its own (`claim`), and
//! a second one there hands over what it was opened with to the first, which raises its window, and
//! ends.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use be_lib_ui_types::files::FileSource;
use be_lib_window_system::opened::{Opened, OpenedWith, send};

use crate::opened::file;

const LOCK: &str = "instance.lock";
const ADDRESS: &str = "instance";
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
const SHOWN: &str = "shown";
/// The most bytes a second start hands over, more than a command line holds.
const MOST: u64 = 1 << 22;

pub enum Claim {
    First(Instance),
    Running(Running),
}

/// The one start that holds the directory, while it lives.
pub struct Instance {
    _lock: File,
    listener: TcpListener,
    token: String,
}

/// Another start holds the directory.
pub struct Running {
    directory: PathBuf,
}

/// Claims `directory` for this process, unless another runs on it.
pub fn claim(directory: &Path) -> Result<Claim, String> {
    let path = directory.join(LOCK);
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|error| format!("could not open {}: {error}", path.display()))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Ok(Claim::Running(Running {
                directory: directory.to_owned(),
            }));
        }
        Err(TryLockError::Error(error)) => {
            return Err(format!("could not lock {}: {error}", path.display()));
        }
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|error| format!("could not listen for a second start: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let token = uuid::Uuid::new_v4().simple().to_string();
    let written = directory.join(format!("{ADDRESS}.new"));
    write_for_this_user(&written, &format!("{port} {token}\n"))
        .and_then(|()| std::fs::rename(&written, directory.join(ADDRESS)))
        .map_err(|error| {
            format!(
                "could not write {}: {error}",
                directory.join(ADDRESS).display()
            )
        })?;
    Ok(Claim::First(Instance {
        _lock: lock,
        listener,
        token,
    }))
}

/// Writes `text` to `path`, which on Unix no other user may read: who knows the token opens the
/// program with what they like.
fn write_for_this_user(path: &Path, text: &str) -> io::Result<()> {
    // One left behind would keep the mode it has.
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

impl Instance {
    /// Opens this process's program with what each later start hands over, from now on.
    pub fn serve(self) {
        self.hand_to(send);
    }

    fn hand_to(self, opened: impl Fn(Opened) + Send + 'static) {
        std::thread::spawn(move || {
            let instance = self;
            for stream in instance.listener.incoming() {
                let Ok(stream) = stream else {
                    continue;
                };
                if let Err(error) = answer(stream, &instance.token, &opened) {
                    eprintln!("beui: a second start was not answered: {error}");
                }
            }
        });
    }
}

fn answer(stream: TcpStream, token: &str, opened: &impl Fn(Opened)) -> io::Result<()> {
    stream.set_read_timeout(Some(ANSWER_WITHIN))?;
    stream.set_write_timeout(Some(ANSWER_WITHIN))?;
    let with = read(BufReader::new(&stream), token).map_err(io::Error::other)?;
    opened(Opened { window: None, with });
    writeln!(&stream, "{SHOWN}")
}

impl Running {
    /// Opens the program that runs with `with`, and raises its window.
    pub fn hand_over(&self, with: &[OpenedWith]) -> Result<(), String> {
        let path = self.directory.join(ADDRESS);
        let address = std::fs::read_to_string(&path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        let (port, token) = address
            .trim()
            .split_once(' ')
            .and_then(|(port, token)| Some((port.parse::<u16>().ok()?, token)))
            .ok_or_else(|| format!("{} does not hold a port and a token", path.display()))?;
        let request = request(token, with)?;
        let stream = TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            ANSWER_WITHIN,
        )
        .map_err(|error| format!("could not reach it: {error}"))?;
        let talk = || -> io::Result<String> {
            stream.set_read_timeout(Some(ANSWER_WITHIN))?;
            stream.set_write_timeout(Some(ANSWER_WITHIN))?;
            (&stream).write_all(&request)?;
            let mut answer = String::new();
            BufReader::new(&stream).read_line(&mut answer)?;
            Ok(answer)
        };
        let answer = talk().map_err(|error| format!("it did not answer: {error}"))?;
        match answer.trim() {
            SHOWN => Ok(()),
            other => Err(format!("it answered {other:?}")),
        }
    }
}

/// A line of the token and how many bytes follow, then each of `with`: a letter for what it is, its
/// text, and a NUL, which neither an address nor a path holds.
fn request(token: &str, with: &[OpenedWith]) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    for with in with {
        let (kind, text) = match with {
            OpenedWith::Link(link) => ('L', link.as_str()),
            OpenedWith::Notification(opens) => ('N', opens.as_str()),
            OpenedWith::File(file) => match &file.source {
                FileSource::Path(path) => (
                    'F',
                    path.to_str()
                        .ok_or_else(|| format!("{} is not Unicode", path.display()))?,
                ),
                _ => return Err(format!("{} has no path to hand over", file.name)),
            },
        };
        if text.contains('\0') {
            return Err(format!("{text:?} holds a NUL"));
        }
        body.extend(format!("{kind}{text}\0").into_bytes());
    }
    let mut request = format!("{token} {}\n", body.len()).into_bytes();
    request.extend(body);
    Ok(request)
}

/// What `request` handed over, if it knew `token`.
fn read(request: impl BufRead, token: &str) -> Result<Vec<OpenedWith>, String> {
    let mut request = request.take(MOST);
    let mut line = String::new();
    request
        .read_line(&mut line)
        .map_err(|error| error.to_string())?;
    let Some((given, length)) = line.trim_end().split_once(' ') else {
        return Err("it asked for nothing".to_owned());
    };
    if given != token {
        return Err("it did not know this start's token".to_owned());
    }
    let length: u64 = length
        .parse()
        .map_err(|_| "it did not say how much it hands over".to_owned())?;
    let mut body = String::new();
    let read = request
        .take(length)
        .read_to_string(&mut body)
        .map_err(|error| error.to_string())?;
    if read as u64 != length {
        return Err(format!("it handed over {read} bytes of {length}"));
    }
    body.split_terminator('\0')
        .map(|with| {
            Ok(match with.split_at_checked(1) {
                Some(("L", link)) => OpenedWith::Link(link.to_owned()),
                Some(("N", opens)) => OpenedWith::Notification(opens.to_owned()),
                Some(("F", path)) => OpenedWith::File(file(PathBuf::from(path))),
                _ => return Err(format!("it handed over {with:?}, which means nothing")),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
