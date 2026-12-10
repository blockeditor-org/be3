use std::collections::BTreeMap;
use std::sync::Mutex;

/// Each be-host's last crash, by the be-host the thread that panicked works for
/// (`crate::shell`): a thread of no other's is the process's own be-host's.
static LAST_PANIC: Mutex<BTreeMap<u64, String>> = Mutex::new(BTreeMap::new());
/// Each be-host's crash before it last started, as its report file held it.
static PREVIOUS_PANIC: Mutex<BTreeMap<u64, String>> = Mutex::new(BTreeMap::new());

/// Held by each of this crate's tests that panics outside `be_wasm_panic::contain` on purpose:
/// once a test has `install`ed the hook, which stays for the whole test binary, such a panic
/// replaces the report another test is about to `take`.
#[cfg(test)]
pub(crate) fn loose_panics_in_turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    lock(&TURN)
}

/// Where each be-host writes its crash, by the be-host (`report_in`).
#[cfg(any(not(target_arch = "wasm32"), be_guest))]
static REPORT_FILE: Mutex<BTreeMap<u64, std::path::PathBuf>> = Mutex::new(BTreeMap::new());

/// Where the be-host this thread works for writes its crash, if it said.
#[cfg(any(not(target_arch = "wasm32"), be_guest))]
fn report_file() -> Option<std::path::PathBuf> {
    lock(&REPORT_FILE).get(&crate::shell::current()).cloned()
}

/// Puts be-host's hook in place: a panic outside `be_wasm_panic::contain` is the whole host's
/// crash, kept for `take` and written to last-panic.txt; one inside it is logged and left to
/// whoever contained it.
pub fn install() {
    be_wasm_panic::set_hook(Box::new(hook));
}

fn hook(info: &std::panic::PanicHookInfo<'_>) {
    let report = format!("{info}\n\n{}", backtrace());
    let contained = be_wasm_panic::containing();
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed");
    let what = match contained {
        true => "panicked, and the panic was contained",
        false => "panicked",
    };
    #[cfg(all(target_arch = "wasm32", not(be_guest)))]
    web_sys::console::error_1(&format!("be-host's thread '{name}' {what}: {report}").into());
    #[cfg(any(not(target_arch = "wasm32"), be_guest))]
    eprintln!("be-host: thread '{name}' {what}: {report}");
    if contained {
        return;
    }
    #[cfg(any(not(target_arch = "wasm32"), be_guest))]
    if let Some(path) = report_file() {
        let _ = std::fs::write(path, &report);
    }
    lock(&LAST_PANIC).insert(crate::shell::current(), report);
}

pub fn summary(report: &str) -> &str {
    report.split("\n\n").next().unwrap_or(report)
}

#[cfg(any(not(target_arch = "wasm32"), be_guest))]
pub fn report_in(data_dir: &std::path::Path) {
    let path = data_dir.join("last-panic.txt");
    let shell = crate::shell::current();
    if let Ok(report) = std::fs::read_to_string(&path) {
        lock(&PREVIOUS_PANIC).entry(shell).or_insert(report);
    }
    lock(&REPORT_FILE).insert(shell, path);
}

pub fn take() -> Option<String> {
    lock(&LAST_PANIC).remove(&crate::shell::current())
}

pub fn take_previous() -> Option<String> {
    let report = lock(&PREVIOUS_PANIC).remove(&crate::shell::current())?;
    forget();
    Some(report)
}

#[cfg_attr(
    any(not(target_os = "linux"), target_arch = "wasm32"),
    allow(dead_code, unused_variables)
)]
pub fn persist(report: &str) {
    #[cfg(any(not(target_arch = "wasm32"), be_guest))]
    if let Some(path) = report_file() {
        let _ = std::fs::write(path, report);
    }
}

pub fn forget() {
    #[cfg(any(not(target_arch = "wasm32"), be_guest))]
    if let Some(path) = report_file() {
        let _ = std::fs::remove_file(path);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(all(target_arch = "wasm32", not(be_guest)))]
fn backtrace() -> String {
    if let Ok(error) = js_sys::Reflect::get(&js_sys::global(), &"Error".into()) {
        let _ = js_sys::Reflect::set(&error, &"stackTraceLimit".into(), &64.into());
    }
    js_sys::Reflect::get(&js_sys::Error::new(""), &"stack".into())
        .ok()
        .and_then(|stack| stack.as_string())
        .unwrap_or_default()
}

#[cfg(any(not(target_arch = "wasm32"), be_guest))]
fn backtrace() -> String {
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    #[cfg(target_os = "android")]
    let trace = trace
        .lines()
        .map(|line| match library_offset(line) {
            Some(offset) => format!("{line} {offset}"),
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    trace
}

// unsafe(ffi)
#[cfg(target_os = "android")]
fn library_offset(line: &str) -> Option<String> {
    let hex = line
        .split_whitespace()
        .find_map(|word| word.strip_prefix("0x"))?;
    let address = usize::from_str_radix(hex, 16).ok()?;
    let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
    if unsafe { libc::dladdr(address as *const libc::c_void, &mut info) } == 0
        || info.dli_fname.is_null()
    {
        return None;
    }
    let file = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) }.to_string_lossy();
    let name = file.rsplit('/').next().unwrap_or(&file);
    Some(format!("({name}+{:#x})", address - info.dli_fbase as usize))
}

#[cfg(test)]
mod tests;
