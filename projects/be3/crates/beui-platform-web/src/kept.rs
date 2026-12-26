//! The files the page keeps for the program (be-lib-ui-types' `KeptFile`): each one picked in
//! a file dialog or dropped on the page, kept as the browser's `File`, which is read a range at
//! a time, so a large one is never held whole in the page's memory.

use std::cell::RefCell;
use std::collections::BTreeMap;

use be_lib_ui_types::files::KeptFile;
use wasm_bindgen_futures::JsFuture;

thread_local! {
    static KEPT: RefCell<(u64, BTreeMap<u64, web_sys::File>)> = RefCell::default();
}

/// Keeps `file` until the program lets it go (`let_go_kept`).
pub(crate) fn keep(file: web_sys::File) -> KeptFile {
    // A browser's file is at most 2^53 bytes, which a f64 holds exactly.
    let size = file.size() as u64;
    let id = KEPT.with(|kept| {
        let (last, files) = &mut *kept.borrow_mut();
        *last += 1;
        files.insert(*last, file);
        *last
    });
    KeptFile { id, size }
}

/// Reads up to `length` bytes from `offset` of the kept file `id`, answering `deliver` once the
/// browser has read them.
pub fn read_kept(
    id: u64,
    offset: u64,
    length: u32,
    deliver: impl FnOnce(Result<Vec<u8>, String>) + 'static,
) {
    let Some(file) = KEPT.with(|kept| kept.borrow().1.get(&id).cloned()) else {
        deliver(Err("the page keeps no such file".to_owned()));
        return;
    };
    let start = offset as f64;
    let end = offset.saturating_add(u64::from(length)) as f64;
    let blob = match file.slice_with_f64_and_f64(start, end) {
        Ok(blob) => blob,
        Err(_) => {
            deliver(Err(format!("{} could not be read", file.name())));
            return;
        }
    };
    wasm_bindgen_futures::spawn_local(async move {
        let read = JsFuture::from(blob.array_buffer())
            .await
            .map(|buffer| js_sys::Uint8Array::new(&buffer).to_vec())
            .map_err(|_| format!("{} could not be read", file.name()));
        deliver(read);
    });
}

/// Forgets the kept file `id`, which the program reads no more.
pub fn let_go_kept(id: u64) {
    KEPT.with(|kept| kept.borrow_mut().1.remove(&id));
}
