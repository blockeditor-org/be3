//! `bootstrap re-relay tunnel-probe --upstream HOST`: times each way between here and the upstream's tunnel end through
//! the environment's proxy, one way against the server's clock (both clocks are taken to be kept by NTP, so to a few
//! milliseconds) and by how lines sent 100 ms apart arrive. Authorization comes from BE3_NL_TOKEN, when set.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http::{Method, Request, StatusCode};
use http_body::Frame;
use http_body_util::BodyExt as _;

use super::body::RelayBody;
use super::tunnel::TUNNEL_PATH;
use super::upstream::Outer;
use crate::Result;

fn unix_nanos() -> i128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as i128)
}

fn milliseconds(nanos: i128) -> String {
    format!("{:.0} ms", nanos as f64 / 1e6)
}

fn summary(what: &str, values: &[i128]) {
    if values.is_empty() {
        println!("{what}: nothing");
        return;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    println!(
        "{what}: min {}, median {}, 90th {}, max {} ({})",
        milliseconds(sorted[0]),
        milliseconds(sorted[sorted.len() / 2]),
        milliseconds(sorted[sorted.len() * 9 / 10]),
        milliseconds(sorted[sorted.len() - 1]),
        sorted.len()
    );
}

pub async fn probe(upstream: &str) -> Result<ExitCode> {
    let outer = Outer::https(upstream, 4)?;
    let token = std::env::var("BE3_NL_TOKEN")
        .ok()
        .filter(|token| !token.is_empty());
    let request = |method: Method, path: &str, body: RelayBody| {
        let mut request = Request::builder()
            .method(method)
            .uri(outer.url(&format!("{TUNNEL_PATH}/{path}")));
        if let Some(token) = &token {
            request = request.header(http::header::AUTHORIZATION, format!("Bearer {token}"));
        }
        request.body(body).map_err(|error| error.to_string())
    };
    let read = |outer: Arc<Outer>, request: Request<RelayBody>, what: &'static str| async move {
        let response = outer.request(request).await?;
        let status = response.status();
        let body = response
            .into_body()
            .collect()
            .await
            .map_err(|error| error.to_string())?
            .to_bytes();
        if status != StatusCode::OK {
            return Err(format!(
                "{what} answered {status}: {}",
                String::from_utf8_lossy(&body)
            ));
        }
        Ok::<_, String>(String::from_utf8_lossy(&body).into_owned())
    };

    let mut round_trips = Vec::new();
    let mut ups = Vec::new();
    for _ in 0..20 {
        let sent = unix_nanos();
        let started = Instant::now();
        let answer = read(
            Arc::clone(&outer),
            request(
                Method::POST,
                "probe-up",
                RelayBody::data(Bytes::from_static(b"probe")),
            )?,
            "probe-up",
        )
        .await?;
        round_trips.push(started.elapsed().as_nanos() as i128);
        let arrived: i128 = answer.trim().parse().unwrap_or(0);
        ups.push(arrived - sent);
    }
    summary("POST round trip", &round_trips);
    summary("POST one way up (server clock minus ours)", &ups);

    // One POST whose body is a line every 100 ms for 5 s: if the proxy passes it along as it comes, each line arrives
    // in about the one-way time down; if it collects the whole body first, the first line arrives 5 s late.
    let (sender, body) = RelayBody::channel(1);
    tokio::spawn(async move {
        for _ in 0..50 {
            let line = format!("{}\n", unix_nanos());
            if sender.send(Frame::data(Bytes::from(line))).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    let answer = read(
        Arc::clone(&outer),
        request(Method::POST, "probe-stream", body)?,
        "probe-stream",
    )
    .await?;
    let streamed: Vec<i128> = answer
        .split_whitespace()
        .filter_map(|field| field.parse().ok())
        .collect();
    summary(
        "One streaming POST, a line every 100 ms: one way up for each line",
        &streamed,
    );
    if let (Some(first), Some(last)) = (streamed.first(), streamed.last()) {
        println!(
            "  first line {}, last line {}",
            milliseconds(*first),
            milliseconds(*last)
        );
    }

    for size in [32, 4096] {
        let response = outer
            .request(request(
                Method::GET,
                &format!("probe-down?size={size}"),
                RelayBody::empty(),
            )?)
            .await?;
        if response.status() != StatusCode::OK {
            return Err(format!("probe-down answered {}", response.status()));
        }
        let mut body = response.into_body();
        let mut pending = Vec::new();
        let (mut downs, mut gaps) = (Vec::new(), Vec::new());
        let mut bunched = 0;
        let mut last: Option<Instant> = None;
        while let Some(Ok(frame)) = body.frame().await {
            let Ok(data) = frame.into_data() else {
                continue;
            };
            pending.extend_from_slice(&data);
            while let Some(end) = pending.iter().position(|&byte| byte == b'\n') {
                let line: Vec<u8> = pending.drain(..=end).collect();
                let now = Instant::now();
                let sent: i128 = String::from_utf8_lossy(&line).trim().parse().unwrap_or(0);
                downs.push(unix_nanos() - sent);
                if let Some(last) = last {
                    let gap = now.duration_since(last);
                    gaps.push(gap.as_nanos() as i128);
                    if gap < Duration::from_millis(20) {
                        bunched += 1;
                    }
                }
                last = Some(now);
            }
        }
        println!(
            "GET lines of {size} bytes, sent every 100 ms: {bunched} arrived within 20 ms of the one before"
        );
        summary(
            &format!("  one way down, {size} bytes (our clock minus the server's)"),
            &downs,
        );
        summary(&format!("  gap between arrivals, {size} bytes"), &gaps);
    }
    Ok(ExitCode::SUCCESS)
}
