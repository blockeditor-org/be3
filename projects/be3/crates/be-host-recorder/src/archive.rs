use std::{
    collections::BTreeMap,
    io::{Cursor, ErrorKind, Read as _},
};

use zip::{ZipArchive, result::ZipError};

use crate::{
    logs,
    recorder::Recorded,
    reports::{ABOUT, About, PACKED, TEXT},
};

/// The one file a person saves reports as (`Keeper::zip`).
pub struct Archive {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    /// The files of its recordings, once one was asked for.
    recordings: Option<BTreeMap<String, Vec<u8>>>,
}

/// A report of an `Archive`.
pub struct Marked {
    pub id: u64,
    /// What the person wrote.
    pub text: String,
    pub about: About,
}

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
        file.read_to_end(&mut bytes)
            .map_err(|why| format!("{name}: {why}"))?;
        Ok(Some(bytes))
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
            let about = serde_json::from_slice(&about)
                .map_err(|why| format!("report {id} is of another build than this: {why}"))?;
            let text = self.read(&format!("{id}/{TEXT}"))?.unwrap_or_default();
            let text = String::from_utf8_lossy(&text).into_owned();
            reports.push(Marked { id, text, about });
        }
        Ok(reports)
    }

    /// The recording of a guest of one of its reports, up to that report's mark.
    pub fn recording(&mut self, of: &Recorded) -> Result<Vec<u8>, String> {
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
        let mut recording = Vec::new();
        for file in &of.files {
            recording.extend_from_slice(files.get(file).ok_or_else(|| {
                format!(
                    "the file holds no recordings of this report, or not all of {}'s",
                    of.guest
                )
            })?);
        }
        Ok(recording)
    }
}
