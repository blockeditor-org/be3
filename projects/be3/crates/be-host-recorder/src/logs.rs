//! The files of the recordings, in `reports/logs`: each of a guest holds what it was given from one
//! mark to the next, as zstd frames of whole entries (`log`) appended about once a second, so one
//! whose host was killed is whole but for its last. `{run}.json` is there while that run is where
//! only a fault ends it (`Keeper::in_front`).

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{ErrorKind, Read as _, Write as _},
    path::Path,
    time::{Duration, SystemTime},
};

/// The most bytes the recordings of all guests hold, past which those of the guests that ended
/// first go.
const LARGEST: u64 = 256 << 20;

/// What the files of the guest loaded as `number` in `run` are named by.
pub(crate) fn guest(run: u64, number: usize) -> String {
    format!("{run}-{number}")
}

pub(crate) fn file(guest: &str, part: usize) -> String {
    format!("{guest}-{part}")
}

pub(crate) fn run(run: u64) -> String {
    format!("{run}.json")
}

/// A file of a guest, by its name: the run, the guest's number in it and the file's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Name {
    pub(crate) run: u64,
    pub(crate) guest: usize,
    pub(crate) part: usize,
}

impl Name {
    fn of(name: &str) -> Option<Self> {
        let mut parts = name.split('-');
        let name = Self {
            run: parts.next()?.parse().ok()?,
            guest: parts.next()?.parse().ok()?,
            part: parts.next()?.parse().ok()?,
        };
        parts.next().is_none().then_some(name)
    }

    pub(crate) fn guest(self) -> String {
        guest(self.run, self.guest)
    }

    pub(crate) fn file(self) -> String {
        file(&self.guest(), self.part)
    }
}

pub(crate) struct Found {
    pub(crate) name: Name,
    pub(crate) bytes: u64,
    /// When it was last written, since the epoch.
    pub(crate) at: Duration,
}

/// The files in `directory`, by guest and in order.
pub(crate) fn found(directory: &Path) -> Vec<Found> {
    let entries = std::fs::read_dir(directory).into_iter().flatten().flatten();
    let mut found: Vec<Found> = entries
        .filter_map(|entry| {
            let about = entry.metadata().ok()?;
            let at = about.modified().ok()?;
            Some(Found {
                name: Name::of(entry.file_name().to_str()?)?,
                bytes: about.len(),
                at: at
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default(),
            })
        })
        .collect();
    found.sort_by_key(|file| file.name);
    found
}

/// The runs in `directory` that say a fault alone ends them, and what each says of itself.
pub(crate) fn runs(directory: &Path) -> Vec<(u64, Vec<u8>)> {
    let entries = std::fs::read_dir(directory).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let name = entry.file_name();
            let run = name.to_str()?.strip_suffix(".json")?.parse().ok()?;
            Some((run, std::fs::read(entry.path()).ok()?))
        })
        .collect()
}

/// Appends `bytes` to `path` as one frame, and answers how many the disk took.
pub(crate) fn append(path: &Path, bytes: &[u8]) -> std::io::Result<u64> {
    let packed = zstd::bulk::compress(bytes, 1)?;
    let open = || {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
    };
    let mut file = match open() {
        Err(why) if why.kind() == ErrorKind::NotFound => {
            std::fs::create_dir_all(path.parent().unwrap_or(path))?;
            open()?
        }
        opened => opened?,
    };
    file.write_all(&packed)?;
    Ok(packed.len() as u64)
}

/// What the files of a guest hold, given in order, up to the first frame that is not whole.
pub fn unpack(files: impl IntoIterator<Item = Vec<u8>>) -> Vec<u8> {
    let mut whole = Vec::new();
    for file in files {
        let mut left = file.as_slice();
        while !left.is_empty() {
            let before = whole.len();
            let read = zstd::stream::read::Decoder::with_buffer(&mut left)
                .and_then(|frame| frame.single_frame().read_to_end(&mut whole));
            if read.is_err() {
                whole.truncate(before);
                return whole;
            }
        }
    }
    whole
}

/// How far back what is packed as one finds what it holds already, as a power of two: the most every
/// reader of zstd takes.
const REACH: u32 = 27;

/// One zstd frame with every file that `reports` name, each once and unpacked, and how many of the
/// reports are in it: all, or as many of the first as `room` bytes hold. The guests share their
/// libraries, fonts and frames, so together they are far smaller than their files.
pub(crate) fn pack(
    directory: &Path,
    reports: &[BTreeSet<String>],
    room: u64,
) -> std::io::Result<(Vec<u8>, usize)> {
    let mut packed = zstd::stream::write::Encoder::new(Vec::new(), 3)?;
    packed.long_distance_matching(true)?;
    packed.window_log(REACH)?;
    let mut held = BTreeSet::new();
    for (fitted, files) in reports.iter().enumerate() {
        for name in files.iter().filter(|name| held.insert(*name)) {
            // One that went, or was never written, its report's guest says itself.
            let Ok(file) = std::fs::read(directory.join(name)) else {
                continue;
            };
            let file = unpack([file]);
            packed.write_all(format!("{name} {}\n", file.len()).as_bytes())?;
            packed.write_all(&file)?;
        }
        packed.flush()?;
        // Room for the end of the frame.
        if packed.get_ref().len() as u64 + 16 > room {
            return pack(directory, &reports[..fitted], u64::MAX);
        }
    }
    Ok((packed.finish()?, reports.len()))
}

/// The files `pack` packed, unpacked.
pub(crate) fn packed(packed: &[u8]) -> std::io::Result<BTreeMap<String, Vec<u8>>> {
    let mut read = zstd::stream::read::Decoder::new(packed)?;
    let mut all = Vec::new();
    read.read_to_end(&mut all)?;
    let mut files = BTreeMap::new();
    let mut left = all.as_slice();
    while !left.is_empty() {
        let end = left.iter().position(|byte| *byte == b'\n');
        let line = end.and_then(|end| std::str::from_utf8(&left[..end]).ok());
        let about = line.and_then(|line| line.split_once(' '));
        let file = about.and_then(|(name, length)| {
            let from = line?.len() + 1;
            let to = from.checked_add(length.parse().ok()?)?;
            Some((name, left.get(from..to)?, left.get(to..)?))
        });
        let (name, file, after) = file.ok_or(ErrorKind::InvalidData)?;
        files.insert(name.to_owned(), file.to_vec());
        left = after;
    }
    Ok(files)
}

/// Deletes what nobody has a use for: the files `named` does not hold, but for those `ours` need,
/// which says of each guest whether it still runs and the first of its files it needs; then, past `LARGEST`, those of the guests that ended
/// first. Answers how many bytes are left.
pub(crate) fn tidy(
    directory: &Path,
    named: &BTreeSet<String>,
    ours: &BTreeMap<String, (bool, usize)>,
) -> u64 {
    let gone = |file: &Found| {
        let deleted = std::fs::remove_file(directory.join(file.name.file()));
        crate::reports::said("a recording was not deleted", deleted);
    };
    let (mut left, mut ended) = (0, BTreeMap::<String, (Duration, Vec<Found>)>::new());
    for file in found(directory) {
        let guest = file.name.guest();
        let needs = ours.get(&guest).filter(|needs| file.name.part >= needs.1);
        if needs.is_none() && !named.contains(&file.name.file()) {
            gone(&file);
            continue;
        }
        left += file.bytes;
        if ours.get(&guest).is_none_or(|needs| !needs.0) {
            let (at, files) = ended.entry(guest).or_default();
            *at = file.at.max(*at);
            files.push(file);
        }
    }
    let mut ended: Vec<_> = ended.into_values().collect();
    ended.sort_by_key(|(at, _)| *at);
    for (_, files) in ended {
        if left <= LARGEST {
            break;
        }
        for file in files {
            gone(&file);
            left -= file.bytes;
        }
    }
    left
}

/// Whether `bytes` are more than `tidy` leaves.
pub(crate) fn too_many(bytes: u64) -> bool {
    bytes > LARGEST
}
