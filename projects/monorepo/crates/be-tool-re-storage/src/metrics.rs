//! Counters for Prometheus (projects/monorepo/servers/build/dashboard), served as its text format from a port of their own.

use std::{
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use crate::{
    index::{TIERS, Tier},
    store::Store,
};

#[derive(Default)]
pub struct Metrics {
    pub reads_found: AtomicU64,
    pub reads_missing: AtomicU64,
    pub read_bytes: AtomicU64,
    pub written_blobs: AtomicU64,
    pub written_bytes: AtomicU64,
    pub found_present: AtomicU64,
    pub found_missing: AtomicU64,
    pub results_hit: AtomicU64,
    pub results_missed: AtomicU64,
    pub results_stored: AtomicU64,
    /// Preloads a relay asked for, and the results and bytes they sent.
    pub preloads: AtomicU64,
    pub preloaded_results: AtomicU64,
    pub preloaded_bytes: AtomicU64,
    /// Results dropped because an output was evicted.
    pub results_dropped: AtomicU64,
    pub evicted_blobs: [AtomicU64; 4],
    pub evicted_bytes: [AtomicU64; 4],
    /// Blobs evicted inside the window, because the disk held nothing older.
    pub evicted_inside_window: AtomicU64,
}

impl Metrics {
    pub fn add(counter: &AtomicU64, by: u64) {
        counter.fetch_add(by, Relaxed);
    }

    /// The text Prometheus scrapes.
    pub fn render(&self, store: &Store) -> String {
        let mut out = String::new();
        let counter = |out: &mut String, name: &str, help: &str, values: &[(&str, u64)]| {
            series(
                out,
                "counter",
                name,
                help,
                values
                    .iter()
                    .map(|(labels, value)| ((*labels).to_owned(), *value)),
            );
        };
        let get = |counter: &AtomicU64| counter.load(Relaxed);
        counter(
            &mut out,
            "re_storage_cas_reads_total",
            "Reads of a blob, by whether it was held.",
            &[
                ("{result=\"found\"}", get(&self.reads_found)),
                ("{result=\"missing\"}", get(&self.reads_missing)),
            ],
        );
        counter(
            &mut out,
            "re_storage_cas_read_bytes_total",
            "Bytes of blobs read.",
            &[("", get(&self.read_bytes))],
        );
        counter(
            &mut out,
            "re_storage_cas_written_bytes_total",
            "Bytes of blobs written that were not held before.",
            &[("", get(&self.written_bytes))],
        );
        counter(
            &mut out,
            "re_storage_cas_written_blobs_total",
            "Blobs written that were not held before.",
            &[("", get(&self.written_blobs))],
        );
        counter(
            &mut out,
            "re_storage_find_missing_total",
            "Blobs FindMissingBlobs was asked about, by its answer.",
            &[
                ("{result=\"present\"}", get(&self.found_present)),
                ("{result=\"missing\"}", get(&self.found_missing)),
            ],
        );
        counter(
            &mut out,
            "re_storage_action_results_total",
            "GetActionResult's answers, and results stored.",
            &[
                ("{result=\"hit\"}", get(&self.results_hit)),
                ("{result=\"miss\"}", get(&self.results_missed)),
                ("{result=\"stored\"}", get(&self.results_stored)),
            ],
        );
        counter(
            &mut out,
            "re_storage_preloads_total",
            "Preloads relays asked for, the results they sent, and their bytes before compression.",
            &[
                ("{what=\"preloads\"}", get(&self.preloads)),
                ("{what=\"results\"}", get(&self.preloaded_results)),
                ("{what=\"bytes\"}", get(&self.preloaded_bytes)),
            ],
        );
        counter(
            &mut out,
            "re_storage_action_results_dropped_total",
            "Action results dropped because an output they name was evicted.",
            &[("", get(&self.results_dropped))],
        );
        let tiers = |values: &[AtomicU64; 4]| -> Vec<(String, u64)> {
            TIERS
                .iter()
                .map(|tier| {
                    (
                        format!("{{tier=\"{}\"}}", tier.name()),
                        values[*tier as usize].load(Relaxed),
                    )
                })
                .collect()
        };
        series(
            &mut out,
            "counter",
            "re_storage_evicted_blobs_total",
            "Blobs evicted, by tier.",
            tiers(&self.evicted_blobs),
        );
        series(
            &mut out,
            "counter",
            "re_storage_evicted_bytes_total",
            "Bytes on disk evicted, by tier.",
            tiers(&self.evicted_bytes),
        );
        counter(
            &mut out,
            "re_storage_evicted_inside_window_total",
            "Blobs evicted though a client may still believe them held, because nothing older was left.",
            &[("", get(&self.evicted_inside_window))],
        );

        let state = store.state();
        let gauge = |out: &mut String, name: &str, help: &str, values: &[(String, u64)]| {
            series(out, "gauge", name, help, values.iter().cloned());
        };
        let per_tier = |value: &dyn Fn(Tier) -> u64| -> Vec<(String, u64)> {
            TIERS
                .iter()
                .map(|tier| (format!("{{tier=\"{}\"}}", tier.name()), value(*tier)))
                .collect()
        };
        gauge(
            &mut out,
            "re_storage_bytes",
            "Bytes held on disk, by tier.",
            &per_tier(&|tier| state.bytes[tier as usize]),
        );
        gauge(
            &mut out,
            "re_storage_window_bytes",
            "Bytes held on disk that were used inside the window, by tier: what eviction keeps for clients' sake.",
            &per_tier(&|tier| state.window_bytes[tier as usize]),
        );
        gauge(
            &mut out,
            "re_storage_oldest_seconds",
            "How long ago the least recently used blob of each tier was used.",
            &per_tier(&|tier| state.oldest[tier as usize]),
        );
        gauge(
            &mut out,
            "re_storage_max_bytes",
            "The bytes eviction keeps the store under.",
            &[(String::new(), state.max_bytes)],
        );
        gauge(
            &mut out,
            "re_storage_blob_bytes",
            "The size of every blob held as clients see it, uncompressed: re_storage_bytes before compression.",
            &[(String::new(), state.blob_bytes)],
        );
        gauge(
            &mut out,
            "re_storage_blobs",
            "Blobs held.",
            &[(String::new(), state.blobs)],
        );
        gauge(
            &mut out,
            "re_storage_action_results",
            "Action results held.",
            &[(String::new(), state.results)],
        );
        gauge(
            &mut out,
            "re_storage_slots",
            "Slots with a result.",
            &[(String::new(), state.slots)],
        );
        out
    }
}

fn series(
    out: &mut String,
    kind: &str,
    name: &str,
    help: &str,
    values: impl IntoIterator<Item = (String, u64)>,
) {
    let _ = writeln!(out, "# HELP {name} {help}\n# TYPE {name} {kind}");
    for (labels, value) in values {
        let _ = writeln!(out, "{name}{labels} {value}");
    }
}

/// Answers every request on `listener` with the metrics.
pub async fn serve(listener: TcpListener, store: Arc<Store>) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            continue;
        };
        let store = store.clone();
        tokio::spawn(async move {
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).await;
            let body = store.metrics.render(&store);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; version=0.0.4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        });
    }
}
