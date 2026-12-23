//! The requests an app's fetches make (`network`), over the network the block stack's instance
//! was granted (`net`, be3:capabilities).

use be_sdk_api::Failure;
use be_sdk_api::network::{Header, Request, ResponseHead};
use be_wasm_capabilities_api::net;
use url::Url;

use super::allowed;

/// The longest body answered: the whole of it is held until the app has taken it.
const MAX_BODY_BYTES: u64 = 64 << 20;

/// The most redirects followed.
const MAX_REDIRECTS: usize = 10;

/// Headers for the host they were given for, which one a request is redirected to is not sent.
const CREDENTIALS: [&str; 3] = ["authorization", "cookie", "proxy-authorization"];

/// Sends `request` if its URL is at one of `hosts` (`allowed`) and answers the head and body of
/// the response. A native host answers a redirect as it is, and it is followed here if it leads
/// to one of `hosts` too, so nothing is sent anywhere else. A browser follows them itself and
/// tells only where they ended, so there a request may have reached others by the time it is
/// refused.
pub async fn send(request: Request, hosts: &[String]) -> Result<(ResponseHead, Vec<u8>), Failure> {
    follow(request, hosts, fetch).await
}

async fn follow(
    mut request: Request,
    hosts: &[String],
    mut fetch: impl AsyncFnMut(net::Request) -> Result<net::Response, net::Failure>,
) -> Result<(ResponseHead, Vec<u8>), Failure> {
    let mut url = parse(&request.url)?;
    for _ in 0..=MAX_REDIRECTS {
        if !allowed(url.as_str(), hosts) {
            return Err(Failure::Denied);
        }
        let response = fetch(net::Request {
            method: request.method.clone(),
            url: url.to_string(),
            headers: request
                .headers
                .iter()
                .map(|header| net::Header {
                    name: header.name.clone(),
                    value: header.value.clone(),
                })
                .collect(),
            body: request.body.clone(),
            limit: MAX_BODY_BYTES,
            cookies: false,
        })
        .await
        .map_err(failure)?;
        if !allowed(&response.url, hosts) {
            return Err(Failure::Denied);
        }
        let Some(location) = redirected(&response) else {
            let head = ResponseHead {
                status: response.status,
                headers: response
                    .headers
                    .into_iter()
                    .map(|header| Header {
                        name: header.name,
                        value: header.value,
                    })
                    .collect(),
            };
            return Ok((head, response.body));
        };
        let mut next = url
            .join(location)
            .map_err(|error| Failure::Failed(format!("{location} is not a URL: {error}")))?;
        next.set_fragment(None);
        redirect(&mut request, response.status, next.origin() == url.origin());
        url = next;
    }
    Err(Failure::Failed("redirected too many times".to_owned()))
}

fn parse(url: &str) -> Result<Url, Failure> {
    let mut parsed =
        Url::parse(url).map_err(|error| Failure::Failed(format!("{url} is not a URL: {error}")))?;
    parsed.set_fragment(None);
    Ok(parsed)
}

/// Where `response` redirects to, if it does.
fn redirected(response: &net::Response) -> Option<&str> {
    if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    response
        .headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("location"))
        .map(|header| header.value.as_str())
}

/// Makes `request` the one a redirect of `status` asks for, as browsers do: a 303, or a POST's
/// 301 or 302, is asked for with a bare GET. Credentials stay at the origin they were given for.
fn redirect(request: &mut Request, status: u16, same_origin: bool) {
    let is = |method: &str| request.method.eq_ignore_ascii_case(method);
    let get = match status {
        303 => !is("GET") && !is("HEAD"),
        301 | 302 => is("POST"),
        _ => false,
    };
    if get {
        request.method = "GET".to_owned();
        request.body.clear();
    }
    request.headers.retain(|header| {
        let name = header.name.to_ascii_lowercase();
        !(get && name.starts_with("content-"))
            && (same_origin || !CREDENTIALS.contains(&name.as_str()))
    });
}

fn failure(failure: net::Failure) -> Failure {
    Failure::Failed(match failure {
        net::Failure::TooLarge => {
            format!("the answer is longer than {} MiB", MAX_BODY_BYTES >> 20)
        }
        net::Failure::Invalid(why) | net::Failure::Failed(why) => why,
        net::Failure::Other(_) => "the request failed".to_owned(),
    })
}

#[cfg(be_guest)]
async fn fetch(request: net::Request) -> Result<net::Response, net::Failure> {
    net::guest::fetch(request)
        .await
        .unwrap_or_else(|error| Err(net::Failure::Failed(format!("the host answered {error:?}"))))
}

/// Only the block stack's instance serves editors in the product; what tests serve natively has
/// no network.
#[cfg(not(be_guest))]
async fn fetch(_: net::Request) -> Result<net::Response, net::Failure> {
    Err(net::Failure::Failed(
        "only the block stack's instance has a network".to_owned(),
    ))
}

#[cfg(test)]
mod tests;
