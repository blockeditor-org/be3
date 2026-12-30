use std::{io, sync::Arc, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

pub mod host;
pub mod queue;

use be_tool_build_helper_protocol::{Refusal, is_commit};
use queue::{Asked, Builds, Refused};

const MAX_HEAD_BYTES: usize = 16 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn serve(
    listener: TcpListener,
    builds: Arc<Builds>,
    shutdown: impl Future<Output = ()>,
) -> io::Result<()> {
    let worker = tokio::spawn(Arc::clone(&builds).run());
    tokio::pin!(shutdown);
    let result = loop {
        tokio::select! {
            _ = &mut shutdown => break Ok(()),
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(accepted) => accepted,
                    Err(error) => break Err(error),
                };
                let builds = Arc::clone(&builds);
                tokio::spawn(async move {
                    if let Err(error) = respond(stream, &builds).await {
                        tracing::debug!("request ended: {error}");
                    }
                });
            }
        }
    };
    worker.abort();
    result
}

struct Response {
    status: &'static str,
    body: Vec<u8>,
}

impl Response {
    fn json(status: &'static str, value: &impl serde::Serialize) -> Self {
        let mut body = serde_json::to_vec(value).unwrap();
        body.push(b'\n');
        Self { status, body }
    }

    fn refusal(status: &'static str, error: Option<String>) -> Self {
        Self::json(status, &Refusal { error })
    }
}

async fn respond(mut stream: TcpStream, builds: &Arc<Builds>) -> io::Result<()> {
    let (method, target) = match tokio::time::timeout(READ_TIMEOUT, read_head(&mut stream)).await {
        Ok(head) => head?,
        Err(_) => return Ok(()),
    };
    let response = route(builds, &method, &target).await;
    let head = format!(
        "HTTP/1.1 {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
         cache-control: no-store\r\nconnection: close\r\n\r\n",
        response.status,
        response.body.len(),
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&response.body).await?;
    stream.shutdown().await
}

async fn route(builds: &Arc<Builds>, method: &str, target: &str) -> Response {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let commit = path.strip_prefix("/builds/").unwrap_or_default();
    if !is_commit(commit) {
        let error = "name a build as /builds/ and a full lowercase commit SHA".to_owned();
        return Response::refusal("404 Not Found", Some(error));
    }
    match method {
        "GET" => {
            let mut pairs = query.split('&');
            let from = pairs.find_map(|pair| pair.strip_prefix("from="));
            let from = from.and_then(|from| from.parse().ok()).unwrap_or(0);
            match builds.wait(commit, from).await {
                Some(status) => Response::json("200 OK", &status),
                None => Response::refusal("404 Not Found", None),
            }
        }
        "POST" => {
            let (builds, commit) = (Arc::clone(builds), commit.to_owned());
            match tokio::task::spawn_blocking(move || builds.ask(&commit)).await {
                Ok(Asked::Status(status)) => Response::json("200 OK", &status),
                Ok(Asked::Refused(Refused::Never(error))) => {
                    Response::refusal("422 Unprocessable Entity", Some(error))
                }
                Ok(Asked::Refused(Refused::Later(error))) => {
                    Response::refusal("503 Service Unavailable", Some(error))
                }
                Err(error) => {
                    Response::refusal("500 Internal Server Error", Some(error.to_string()))
                }
            }
        }
        _ => Response::refusal("405 Method Not Allowed", None),
    }
}

async fn read_head(stream: &mut TcpStream) -> io::Result<(String, String)> {
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        head.extend_from_slice(&chunk[..read]);
        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut request = httparse::Request::new(&mut headers);
        match request.parse(&head) {
            Ok(httparse::Status::Complete(_)) => {
                return Ok((
                    request.method.unwrap_or_default().to_owned(),
                    request.path.unwrap_or_default().to_owned(),
                ));
            }
            Ok(httparse::Status::Partial) if head.len() < MAX_HEAD_BYTES => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "bad request head",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests;
