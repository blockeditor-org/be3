use std::io::{Cursor, ErrorKind, Read as _};

use zip::{ZipArchive, result::ZipError};

use crate::{
    logs::{self, Unpacked},
    recorder::Recorded,
    reports::{ABOUT, About, LOGS, TEXT},
};

/// The one file a person saves reports as (`Keeper::zip`).
pub struct Archive(ZipArchive<Cursor<Vec<u8>>>);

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

impl Archive {
    pub fn open(zip: Vec<u8>) -> Result<Self, String> {
        let archive = ZipArchive::new(Cursor::new(zip));
        archive
            .map(Self)
            .map_err(|why| format!("this is no file of reports: {why}"))
    }

    fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let mut file = match self.0.by_name(name) {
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
        let names = self.0.file_names();
        let mut ids: Vec<u64> = names
            .filter_map(|name| name.strip_suffix(ABOUT)?.strip_suffix('/')?.parse().ok())
            .collect();
        ids.sort_unstable();
        let mut reports = Vec::new();
        for id in ids {
            let about = self.read(&format!("{id}/{ABOUT}"))?.unwrap_or_default();
            let about = serde_json::from_slice(&about).map_err(|why| {
                format!("it was written by another build than this, which reads it otherwise: {why}")
            });
            let text = self.read(&format!("{id}/{TEXT}"))?.unwrap_or_default();
            let text = String::from_utf8_lossy(&text).into_owned();
            reports.push(Marked { id, text, about });
        }
        Ok(reports)
    }

    /// The recording of a guest of one of its reports, up to that report's mark.
    pub fn recording(&mut self, of: &Recorded) -> Result<Unpacked, String> {
        let mut files = Vec::new();
        for name in &of.files {
            let file = self.read(&format!("{LOGS}/{name}"))?.ok_or_else(|| {
                format!(
                    "the file holds no recordings of this report, or not all of {}'s",
                    of.guest
                )
            })?;
            files.push((name.clone(), file));
        }
        if files.is_empty() {
            let why = of.left_out.as_deref().unwrap_or("nothing of it was kept");
            return Err(format!("{} was not recorded: {why}", of.guest));
        }
        Ok(logs::unpack(files))
    }
}
