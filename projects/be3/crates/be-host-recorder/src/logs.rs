//! The files of the recordings, in `reports/logs`: each of a guest holds what it was given from one
//! mark to the next, as zstd frames of whole entries (`log`) appended about once a second, so one
//! whose host was killed is whole but for its last. `{run}.json` is there while that run is where
//! only a fault ends it (`Keeper::in_front`). The large frames of a run are files of their own
//! (`large`).

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{ErrorKind, Read as _, Write as _},
    path::Path,
    time::{Duration, SystemTime},
};

use crate::large;

/// The most bytes the recordings of all guests hold, past which those of the guests that ended
/// first go, and then those of the guests that run that were given nothing the longest.
pub(crate) const LARGEST: u64 = 256 << 20;
/// How many are left then at most, so the disk is not gone through again at once.
const ROOM: u64 = LARGEST - (LARGEST >> 4);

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

/// What the files of a guest hold (`unpack`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Unpacked {
    pub recording: Vec<u8>,
    /// The file the rest is lost from, as the disk does not hold all of it.
    pub cut: Option<String>,
}

/// The most bytes the files of one guest unpack to.
const UNPACKED: u64 = 2 << 30;

/// What the files of a guest hold, given in order with their names, up to the first frame that is
/// not whole. A large frame that is not is left out alone.
pub fn unpack(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Unpacked {
    let mut whole = Vec::new();
    for (name, file) in files {
        let mut left = file.as_slice();
        while !left.is_empty() {
            let before = whole.len();
            let room = UNPACKED - before as u64;
            let read = zstd::stream::read::Decoder::with_buffer(&mut left)
                .and_then(|frame| frame.single_frame().take(room).read_to_end(&mut whole));
            if read.is_ok_and(|read| (read as u64) < room) {
                continue;
            }
            whole.truncate(before);
            if large::run(&name).is_none() {
                return Unpacked {
                    recording: whole,
                    cut: Some(name),
                };
            }
            break;
        }
    }
    Unpacked {
        recording: whole,
        cut: None,
    }
}

/// The files of large frames in `directory`, each with its run and how many bytes it has.
pub(crate) fn larges(directory: &Path) -> Vec<(u64, String, u64)> {
    let entries = std::fs::read_dir(directory).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((large::run(&name)?, name, entry.metadata().ok()?.len()))
        })
        .collect()
}

/// A guest of this run something is kept of.
pub(crate) struct Ours {
    pub(crate) runs: bool,
    /// The number of the first of its files it needs.
    pub(crate) first: usize,
    /// The files of the large frames it was given.
    pub(crate) larges: BTreeSet<String>,
}

/// What `tidy` did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Tidied {
    /// How many bytes are left.
    pub(crate) left: u64,
    /// The files it deleted of those that were named.
    pub(crate) lost: BTreeSet<String>,
    /// The guests of this run whose files it deleted.
    pub(crate) crowded: BTreeSet<String>,
}

/// Which guests' files go first of those somebody has a use for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    #[default]
    Unnamed,
    Named,
    Runs,
}

/// How far back what is packed as one finds what it holds already, as a power of two: past the memory
/// of the guest before, up to 42 MB, which shares most with the next one's. Of four guests that each
/// begin with a copy of theirs, 26 makes 7.6 MB in 72 MB of memory, 27 makes 6.8 MB in 140, and 24
/// makes 22 MB in 21.
const REACH: u32 = 26;
/// What follows the length of one the disk did not hold all of.
const CUT: &str = " cut";

/// One zstd frame with the files of `guests`, each once and unpacked, and how many of the guests are
/// in it: all, or as many of the first as `room` bytes hold and `packed` reads, but at least
/// `always`. The guests share their libraries, fonts and frames, so together they are far smaller
/// than their files.
pub(crate) fn pack(
    directory: &Path,
    mut guests: &[&[String]],
    always: usize,
    room: u64,
) -> std::io::Result<(Vec<u8>, usize)> {
    loop {
        match pack_all(directory, guests, always, room)? {
            Ok(packed) => return Ok((packed, guests.len())),
            // The encoder, which holds all it finds things in, went before the next is made.
            Err(fitted) => guests = &guests[..fitted],
        }
    }
}

/// `guests` packed, or how many of them fit if not all do.
fn pack_all(
    directory: &Path,
    guests: &[&[String]],
    always: usize,
    room: u64,
) -> std::io::Result<Result<Vec<u8>, usize>> {
    let mut packed = zstd::stream::write::Encoder::new(Vec::new(), 3)?;
    packed.long_distance_matching(true)?;
    packed.window_log(REACH)?;
    let mut held = BTreeSet::new();
    let mut unpacked = 0;
    for (fitted, files) in guests.iter().enumerate() {
        for name in files.iter().filter(|name| held.insert(*name)) {
            // One that went, or was never written, its guest's report says itself.
            let Ok(file) = std::fs::read(directory.join(name)) else {
                continue;
            };
            let file = unpack([(name.clone(), file)]);
            let cut = if file.cut.is_some() { CUT } else { "" };
            let about = format!("{name} {}{cut}\n", file.recording.len());
            unpacked += (about.len() + file.recording.len()) as u64;
            packed.write_all(about.as_bytes())?;
            packed.write_all(&file.recording)?;
        }
        packed.flush()?;
        // Room for the end of the frame.
        let fits = packed.get_ref().len() as u64 + 16 <= room && unpacked <= UNPACKED;
        if fitted >= always && !fits {
            return Ok(Err(fitted));
        }
    }
    Ok(Ok(packed.finish()?))
}

/// The files `pack` packed, unpacked.
pub(crate) fn packed(packed: &[u8]) -> std::io::Result<BTreeMap<String, Unpacked>> {
    let mut read = zstd::stream::read::Decoder::new(packed)?.take(UNPACKED);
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
            let whole = length.strip_suffix(CUT);
            let to = from.checked_add(whole.unwrap_or(length).parse().ok()?)?;
            let file = Unpacked {
                recording: left.get(from..to)?.to_vec(),
                cut: whole.map(|_| name.to_owned()),
            };
            Some((name, file, left.get(to..)?))
        });
        let (name, file, after) = file.ok_or(ErrorKind::InvalidData)?;
        files.insert(name.to_owned(), file);
        left = after;
    }
    Ok(files)
}

/// Deletes what nobody has a use for: the files `named` does not hold that are not `ours`, those of
/// `run`, nor of another run that is yet to be made a report of, and the large frames none of these
/// was given.
/// Then, past `LARGEST`, those of whole guests, by `Rank` and the last written last, each with the
/// large frames no other is left that was given.
pub(crate) fn tidy(
    directory: &Path,
    named: &BTreeSet<String>,
    run: u64,
    mut ours: BTreeMap<String, Ours>,
) -> Tidied {
    let gone = |file: &str| {
        let deleted = std::fs::remove_file(directory.join(file));
        crate::reports::said("a recording was not deleted", deleted);
    };
    let unreported = runs(directory).into_iter().map(|(run, _)| run);
    let unreported: BTreeSet<u64> = unreported.filter(|other| *other != run).collect();
    let mut tidied = Tidied::default();
    let mut guests = BTreeMap::<String, (Rank, Duration, Vec<Found>)>::new();
    let mut of_runs = BTreeMap::<u64, usize>::new();
    for file in found(directory) {
        let (guest, name) = (file.name.guest(), file.name.file());
        let of = ours.get(&guest);
        let is_named = named.contains(&name);
        let needed = match of {
            Some(of) => file.name.part >= of.first,
            None => unreported.contains(&file.name.run),
        };
        if !needed && !is_named {
            gone(&name);
            continue;
        }
        tidied.left += file.bytes;
        *of_runs.entry(file.name.run).or_default() += 1;
        let (rank, at, files) = guests.entry(guest).or_default();
        *rank = (*rank).max(match (of, is_named) {
            (Some(Ours { runs: true, .. }), _) => Rank::Runs,
            (_, true) => Rank::Named,
            (_, false) => Rank::Unnamed,
        });
        *at = file.at.max(*at);
        files.push(file);
    }
    let mut larges = larges(directory);
    let given = |ours: &BTreeMap<String, Ours>, file: &str| {
        ours.values().any(|of| of.larges.contains(file))
    };
    larges.retain(|(run, file, bytes)| {
        let kept = named.contains(file) || unreported.contains(run) || given(&ours, file);
        if kept {
            tidied.left += bytes;
        } else {
            gone(file);
        }
        kept
    });
    if tidied.left <= LARGEST {
        return tidied;
    }
    let mut guests: Vec<_> = guests.into_iter().collect();
    guests.sort_by_key(|(_, (rank, at, _))| (*rank, *at));
    for (guest, (.., files)) in guests {
        if tidied.left <= ROOM {
            break;
        }
        let mut go = |name: String, bytes: u64| {
            gone(&name);
            tidied.left -= bytes;
            if named.contains(&name) {
                tidied.lost.insert(name);
            }
        };
        let mut last_of = None;
        for file in files {
            go(file.name.file(), file.bytes);
            let more = of_runs.entry(file.name.run).or_default();
            *more -= 1;
            last_of = (*more == 0).then_some(file.name.run);
        }
        let mine = ours.remove(&guest);
        larges.retain(|(run, file, bytes)| {
            let its = mine.as_ref().is_some_and(|mine| mine.larges.contains(file));
            let kept = !(its || last_of == Some(*run)) || given(&ours, file);
            if !kept {
                go(file.clone(), *bytes);
            }
            kept
        });
        if mine.is_some() {
            tidied.crowded.insert(guest);
        }
    }
    tidied
}
