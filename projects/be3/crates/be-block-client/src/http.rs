//! Plain HTTP GET and PUT to any URL, such as a presigned S3 URL that moves an object's bytes
//! (projects/be3/guides/blocks/server.md). Natively each request takes a connection of its own (http or
//! https, through `HTTPS_PROXY` as the websocket does); in the browser it is a CORS `fetch` that
//! sends no cookies, since a presigned URL carries its own authority.

use crate::transport;

/// The longest answer to a PUT that is read; a store answers an upload with an empty body.
const PUT_ANSWER_BYTES: usize = 64 * 1024;

/// What makes a request's connection in place of a socket to its URL's host
/// (`PeerConfig::dial`): only native code has one.
#[cfg(not(target_arch = "wasm32"))]
pub type Dial = be_lib_net::Dial;
#[cfg(target_arch = "wasm32")]
pub type Dial = std::convert::Infallible;

/// Reads the body at `url`, refusing one longer than `limit` bytes without reading it all.
pub async fn get(
    url: &str,
    limit: usize,
    dial: Option<&Dial>,
) -> Result<Vec<u8>, be_lib_net::http::Error> {
    transport::request("GET", url, &[], &[], limit, dial).await
}

/// Uploads `body` to `url` with `headers` (such as `x-amz-checksum-sha256`). The request's
/// `Content-Length` is always the body's length, and `Host`, `Content-Length`, `Connection` and
/// `Transfer-Encoding` in `headers` are ignored: the browser sets them itself.
pub async fn put(
    url: &str,
    headers: &[(String, String)],
    body: Vec<u8>,
    dial: Option<&Dial>,
) -> Result<(), be_lib_net::http::Error> {
    transport::request("PUT", url, headers, &body, PUT_ANSWER_BYTES, dial)
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests;
