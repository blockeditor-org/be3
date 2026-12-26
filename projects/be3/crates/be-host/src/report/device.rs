//! What the device gives the host to run on, and the build that runs: the report's head.

use std::{fmt::Write as _, time::Duration};

/// The report's first lines, of a host that has run for `running` on a display refreshing every
/// `refresh`.
pub(super) fn head(refresh: Option<Duration>, running: Duration) -> String {
    let build = be_lib_build_id::current().unwrap_or("unknown");
    let optimised = match cfg!(debug_assertions) {
        true => "not optimised",
        false => "optimised",
    };
    let mut head = format!(
        "build tree {build}, {optimised}, running for {} s\n",
        running.as_secs()
    );
    let _ = write!(head, "{}, ", system());
    match refresh {
        Some(refresh) => {
            let _ = writeln!(head, "{:.0} Hz", 1.0 / refresh.as_secs_f64());
        }
        None => head.push_str("refresh rate unknown\n"),
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    head.push_str(&cores(std::path::Path::new("/sys/devices/system/cpu")));
    #[cfg(target_os = "android")]
    if let Some(thermal) = thermal() {
        let _ = writeln!(head, "thermal status {thermal} (0 none to 6 shutdown)");
    }
    #[cfg(not(target_arch = "wasm32"))]
    head.push_str(&code());
    head
}

/// One of Android's system properties: empty where it has none of that name.
#[cfg(target_os = "android")]
fn property(name: &std::ffi::CStr) -> String {
    let mut value = [0_u8; libc::PROP_VALUE_MAX as usize];
    // The C library writes the value with its ending zero, at most as long as the buffer.
    // unsafe(ffi)
    let _ = unsafe { libc::__system_property_get(name.as_ptr(), value.as_mut_ptr().cast()) };
    std::ffi::CStr::from_bytes_until_nul(&value)
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(target_os = "android")]
fn system() -> String {
    format!(
        "{} {}, Android {}",
        property(c"ro.product.manufacturer"),
        property(c"ro.product.model"),
        property(c"ro.build.version.release")
    )
}

#[cfg(not(target_os = "android"))]
fn system() -> String {
    match cfg!(target_arch = "wasm32") {
        true => "a browser".to_owned(),
        false => format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    }
}

/// Each core's clock now and its highest, where the system says.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn cores(cpus: &std::path::Path) -> String {
    let count = std::thread::available_parallelism().map_or(1, usize::from);
    let mut text = format!("{count} cores");
    let clock = |core: usize, file: &str| -> Option<u32> {
        let path = cpus.join(format!("cpu{core}/cpufreq/{file}"));
        let kilohertz: u32 = std::fs::read_to_string(path).ok()?.trim().parse().ok()?;
        Some(kilohertz / 1000)
    };
    let mut named = false;
    // As many as a phone or a desktop has: a server's would fill the report.
    for core in 0..32 {
        let Some(highest) = clock(core, "cpuinfo_max_freq") else {
            continue;
        };
        if !std::mem::replace(&mut named, true) {
            text.push_str(", MHz now/highest:");
        }
        let now = clock(core, "scaling_cur_freq").map_or("?".to_owned(), |now| now.to_string());
        let _ = write!(text, " {core}:{now}/{highest}");
    }
    text.push('\n');
    text
}

/// Android's `PowerManager.getCurrentThermalStatus`, which Android 10 added.
#[cfg(target_os = "android")]
fn thermal() -> Option<i32> {
    use jni::{jni_sig, jni_str, objects::JValue};
    if property(c"ro.build.version.sdk")
        .parse()
        .is_ok_and(|sdk: u32| sdk < 29)
    {
        return None;
    }
    beui_host_window::on_activity(|env, activity| {
        let service = env.new_string("power")?;
        let power = env
            .call_method(
                activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(&service)],
            )?
            .l()?;
        let status = env.call_method(
            &power,
            jni_str!("getCurrentThermalStatus"),
            jni_sig!("()I"),
            &[],
        )?;
        status.i()
    })
    .inspect_err(beui_host_window::java_failed)
    .ok()
}

/// The GPU and its driver, the pipelines this start had it make and, where the host keeps them for
/// the next, how much an earlier one left. Compare a start that found none with the next.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn pipelines(draws: bool, made: Option<be_wasm_host::PipelinesMade>) -> String {
    let Some(made) = made else {
        return match draws {
            true => "the GPU is not open yet\n",
            false => "no GPU to draw on\n",
        }
        .to_owned();
    };
    let mut text = format!(
        "GPU {}, driver {}, {} pipelines made in {} ms",
        made.adapter,
        made.driver.trim(),
        made.made,
        made.took.as_millis()
    );
    if let Some(kept) = made.kept {
        let _ = write!(
            text,
            ", {} bytes of them kept before, read in {:.1} ms, ",
            kept.before,
            kept.reading.as_secs_f64() * 1e3
        );
        let _ = match kept.now {
            Some(now) => write!(text, "{now} now"),
            None => write!(text, "not looked at since"),
        };
    }
    text.push('\n');
    text
}

/// Of each guest, how many of the modules it had compiled first came from the code cache, and
/// the bytes of optimised code last kept of them. A library counts for the guest first linked
/// against it.
#[cfg(not(target_arch = "wasm32"))]
fn code() -> String {
    let mut guests: Vec<(String, usize, usize, usize)> = Vec::new();
    for kept in be_wasm_host::code_kept() {
        let at = guests
            .iter()
            .position(|(guest, ..)| *guest == kept.guest)
            .unwrap_or_else(|| {
                guests.push((kept.guest, 0, 0, 0));
                guests.len() - 1
            });
        let (_, loaded, modules, bytes) = &mut guests[at];
        *loaded += usize::from(kept.loaded);
        *modules += 1;
        *bytes += kept.optimised;
    }
    if guests.is_empty() {
        return "V8 keeps no code cache\n".to_owned();
    }
    let mut text =
        "V8, modules from the code cache and optimised code kept (main is the root):".to_owned();
    for (guest, loaded, modules, bytes) in guests {
        let _ = write!(text, " {guest} {loaded}/{modules} {} KB;", bytes / 1024);
    }
    text.push('\n');
    text
}
