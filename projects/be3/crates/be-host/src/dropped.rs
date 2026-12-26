//! Reading the files dropped on the window or picked, which the root asks for by range
//! (`host.read-dropped`), from wherever the platform left them (`FileSource`).

use beui::FileSource;

/// How many bytes `source` holds, or none for one that cannot be read by range: a folder, a pipe,
/// or a file the host may not read.
pub(crate) fn size(source: &FileSource) -> Option<u64> {
    match source {
        FileSource::Path(path) => file_size(&std::fs::metadata(path).ok()?),
        FileSource::Open(file) => file_size(&file.metadata().ok()?),
        FileSource::Kept(kept) => Some(kept.size),
        FileSource::Bytes(bytes) => Some(bytes.len() as u64),
    }
}

fn file_size(metadata: &std::fs::Metadata) -> Option<u64> {
    metadata.is_file().then_some(metadata.len())
}

/// Reads up to `length` bytes of `source` from `offset`, off the frame's thread where the disk
/// holds them.
pub(crate) fn read(
    source: FileSource,
    offset: u64,
    length: u32,
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
) {
    match source {
        FileSource::Path(path) => on_a_thread(deliver, move || {
            std::fs::File::open(&path)
                .and_then(|file| read_at(&file, offset, length))
                .map_err(|error| format!("{}: {error}", path.display()))
        }),
        FileSource::Open(file) => on_a_thread(deliver, move || {
            read_at(&file, offset, length).map_err(|error| error.to_string())
        }),
        FileSource::Kept(kept) => read_kept(kept.id, offset, length, deliver),
        FileSource::Bytes(bytes) => {
            let start = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(bytes.len());
            let end = start.saturating_add(length as usize).min(bytes.len());
            deliver(Ok(bytes[start..end].to_vec()));
        }
    }
}

/// Lets go of what the platform keeps of `source`, which the root let go of.
pub(crate) fn let_go(source: FileSource) {
    match source {
        #[cfg(target_arch = "wasm32")]
        FileSource::Kept(kept) => beui_host::native::let_go_kept(kept.id),
        source => drop(source),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn on_a_thread(
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
    read: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
) {
    std::thread::spawn(move || deliver(read()));
}

/// The web's page has no files of the system's, and never waits
/// (projects/be3/decisions/the_web_page_never_waits.md).
#[cfg(target_arch = "wasm32")]
fn on_a_thread(
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
    _read: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
) {
    deliver(Err("the web's page reads no files".to_owned()));
}

/// Up to `length` bytes of `file` from `offset`, fewer only where it ends. Several threads may read
/// one open file so: none counts on where another left it.
fn read_at(file: &std::fs::File, offset: u64, length: u32) -> std::io::Result<Vec<u8>> {
    let held = file.metadata()?.len().saturating_sub(offset);
    let mut read = vec![0; usize::try_from(held.min(length.into())).unwrap_or(0)];
    let mut filled = 0;
    while filled < read.len() {
        match some_at(file, &mut read[filled..], offset + filled as u64) {
            Ok(0) => break,
            Ok(count) => filled += count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    read.truncate(filled);
    Ok(read)
}

#[cfg(unix)]
fn some_at(file: &std::fs::File, into: &mut [u8], offset: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, into, offset)
}

#[cfg(windows)]
fn some_at(file: &std::fs::File, into: &mut [u8], offset: u64) -> std::io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, into, offset)
}

#[cfg(not(any(unix, windows)))]
fn some_at(_file: &std::fs::File, _into: &mut [u8], _offset: u64) -> std::io::Result<usize> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Reads a file the page keeps for the host (beui-platform-web's `read_kept`).
#[cfg(target_arch = "wasm32")]
fn read_kept(
    id: u64,
    offset: u64,
    length: u32,
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
) {
    beui_host::native::read_kept(id, offset, length, deliver);
}

#[cfg(not(target_arch = "wasm32"))]
fn read_kept(
    _id: u64,
    _offset: u64,
    _length: u32,
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
) {
    deliver(Err("only the web's page keeps files".to_owned()));
}

#[cfg(all(test, unix))]
mod tests;
