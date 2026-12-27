use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
};

use be_host_root::keeper::Zip;
use zip::{ZipArchive, result::ZipError};

use crate::{
    logs::{self, Unpacked},
    recorder::{ROOT, Recorded},
    reports::{ABOUT, About, LOGS, PERFORMANCE, PICTURE, SMALL, TEXT},
};

/// The one file a person saves reports as (`Keeper::zip`).
pub struct Archive {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    /// The files of its recordings, once one was asked for.
    recordings: Option<BTreeMap<String, Unpacked>>,
}

/// A report of an `Archive`.
pub struct Marked {
    pub id: u64,
    /// What the person wrote.
    pub text: String,
    /// What it is of, or why this build cannot read that.
    pub about: Result<About, String>,
}

/// The most bytes of one file in it that are read, several times what any holds.
const LARGEST: u64 = 256 << 20;

/// Where it holds the recordings (`logs::pack`).
const PACKED: &str = "recordings.zst";
/// Where it says which recordings of which reports are not in it, and which reports have only small
/// pictures.
const WITHOUT: &str = "without-recordings.txt";
const SMALL_ONES: &str = "small-pictures.txt";
/// The most bytes one holds as it is written, which a chat still takes.
const FULL: u64 = 25 * 1000 * 1000;

impl Archive {
    pub fn open(zip: Vec<u8>) -> Result<Self, String> {
        let archive = ZipArchive::new(Cursor::new(zip));
        archive
            .map(|zip| Self {
                zip,
                recordings: None,
            })
            .map_err(|why| format!("this is no file of reports: {why}"))
    }

    fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let mut file = match self.zip.by_name(name) {
            Ok(file) => file,
            Err(ZipError::FileNotFound) => return Ok(None),
            Err(ZipError::Io(why)) if why.kind() == ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(format!("{name}: {why}")),
        };
        let mut bytes = Vec::new();
        let read = file.by_ref().take(LARGEST).read_to_end(&mut bytes);
        match read {
            Ok(read) if (read as u64) < LARGEST => Ok(Some(bytes)),
            Ok(_) => Err(format!("{name} is larger than any be-host writes")),
            Err(why) => Err(format!("{name}: {why}")),
        }
    }

    /// The reports in it, the oldest first.
    pub fn reports(&mut self) -> Result<Vec<Marked>, String> {
        let names = self.zip.file_names();
        let mut ids: Vec<u64> = names
            .filter_map(|name| name.strip_suffix(ABOUT)?.strip_suffix('/')?.parse().ok())
            .collect();
        ids.sort_unstable();
        let mut reports = Vec::new();
        for id in ids {
            let about = self.read(&format!("{id}/{ABOUT}"))?.unwrap_or_default();
            let about = serde_json::from_slice(&about).map_err(|why| {
                format!(
                    "it was written by another build than this, which reads it otherwise: {why}"
                )
            });
            let text = self.read(&format!("{id}/{TEXT}"))?.unwrap_or_default();
            let text = String::from_utf8_lossy(&text).into_owned();
            reports.push(Marked { id, text, about });
        }
        Ok(reports)
    }

    /// The recording of a guest of one of its reports, up to that report's mark.
    pub fn recording(&mut self, of: &Recorded) -> Result<Unpacked, String> {
        if of.files.is_empty() {
            let why = of.left_out.as_deref().unwrap_or("nothing of it was kept");
            return Err(format!("{} was not recorded: {why}", of.guest));
        }
        let files = match self.recordings.take() {
            Some(files) => files,
            None => {
                let packed = self.read(PACKED)?.unwrap_or_default();
                logs::packed(&packed).map_err(|why| format!("{PACKED}: {why}"))?
            }
        };
        let files = self.recordings.insert(files);
        let mut whole = Unpacked::default();
        for name in &of.files {
            let file = files.get(name).ok_or_else(|| {
                format!(
                    "the file holds no recordings of this report, or not all of {}'s",
                    of.guest
                )
            })?;
            whole.recording.extend_from_slice(&file.recording);
            if file.cut.is_some() {
                whole.cut.clone_from(&file.cut);
                break;
            }
        }
        Ok(whole)
    }
}

/// The guests of a report, the one to have first: the root, through which the person did all they
/// did, then those that had the pointer or the keyboard last, the one in front before any, then
/// those that stepped last.
fn by_use(recorded: &[Recorded]) -> Vec<&Recorded> {
    let mut guests: Vec<_> = recorded.iter().collect();
    guests.sort_by_key(|of| (of.guest != ROOT, std::cmp::Reverse((of.input, of.last))));
    guests
}

/// How many guests of the newest report are in a file however large that makes it: the root and the
/// one in front.
const ALWAYS: usize = 2;

/// One file with every file of `reports`, of those in `directory`, and the recordings they name
/// (`named`). One that would be larger than a chat takes (`FULL`) goes without some of those, though
/// never the `ALWAYS` first of the newest, which may make it larger still: a report's before any of
/// a newer one, and in each those of the guests of the least use (`by_use`). If it would be too
/// large without any of them, the pictures of the oldest are those of the list.
pub(crate) fn write(
    directory: &Path,
    reports: &[u64],
    named: &BTreeMap<u64, Vec<Recorded>>,
) -> Result<Zip, String> {
    let of = |report: u64| directory.join(report.to_string());
    let told = |why: zip::result::ZipError| why.to_string();
    let size = |path: PathBuf| std::fs::metadata(path).map_or(0, |about| about.len());
    let mut newest = reports.to_vec();
    newest.sort_unstable_by(|one, other| other.cmp(one));
    let files = reports.iter().flat_map(|report| {
        [ABOUT, TEXT, PERFORMANCE, PICTURE].map(|name| size(of(*report).join(name)))
    });
    let (mut bytes, mut small) = (files.sum::<u64>(), Vec::new());
    for report in newest.iter().rev() {
        if bytes <= FULL {
            break;
        }
        let [whole, reduced] = [PICTURE, SMALL].map(|name| size(of(*report).join(name)));
        if whole > reduced {
            bytes -= whole - reduced;
            small.push(*report);
        }
    }
    if bytes > FULL {
        return Err("they are too many for one file, so save fewer at once".to_owned());
    }
    let mut always = ALWAYS;
    let mut guests = Vec::new();
    for (at, report) in newest.iter().enumerate() {
        let of = named.get(report).map_or(Vec::new(), |of| by_use(of));
        if at == 0 {
            always = always.min(of.len());
        }
        guests.extend(of.into_iter().map(|of| (*report, of)));
    }
    let files: Vec<&[String]> = guests.iter().map(|(_, of)| of.files.as_slice()).collect();
    let recordings = logs::pack(&directory.join(LOGS), &files, always, FULL - bytes);
    let (recordings, fitted) = recordings.map_err(|why| why.to_string())?;
    let held: BTreeSet<&String> = files[..fitted].iter().copied().flatten().collect();
    let mut without = guests.split_off(fitted);
    without.retain(|(_, of)| of.files.iter().any(|file| !held.contains(file)));

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let packed = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    // Pictures and recordings are packed already.
    let stored = packed.compression_method(zip::CompressionMethod::Stored);
    zip.set_comment(be_lib_build_id::RECORDER).map_err(told)?;
    let mut add = |name: String, path: PathBuf, options| {
        let Ok(bytes) = std::fs::read(path) else {
            return Ok(());
        };
        zip.start_file(name, options).map_err(told)?;
        zip.write_all(&bytes).map_err(|why| why.to_string())
    };
    for report in reports {
        let picture = match small.contains(report) {
            true => SMALL,
            false => PICTURE,
        };
        for name in [ABOUT, TEXT, PERFORMANCE, picture] {
            let options = if name == picture { stored } else { packed };
            add(format!("{report}/{name}"), of(*report).join(name), options)?;
        }
    }
    zip.start_file(PACKED, stored).map_err(told)?;
    zip.write_all(&recordings).map_err(|why| why.to_string())?;
    let guests = without
        .iter()
        .map(|(report, of)| format!("{report} {}", of.guest));
    let pictures = small.iter().map(u64::to_string);
    for (name, said) in [
        (WITHOUT, guests.collect()),
        (SMALL_ONES, pictures.collect()),
    ] {
        let said: Vec<String> = said;
        if !said.is_empty() {
            zip.start_file(name, packed).map_err(told)?;
            zip.write_all(said.join("\n").as_bytes())
                .map_err(|why| why.to_string())?;
        }
    }
    let bytes = zip.finish().map(Cursor::into_inner).map_err(told)?;
    let mut without: Vec<u64> = without.into_iter().map(|(report, _)| report).collect();
    without.dedup();
    Ok(Zip {
        bytes,
        without,
        small,
    })
}
