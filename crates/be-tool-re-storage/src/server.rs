//! The services buck2, bb-scheduler and bb-worker call: the CAS, the action cache, ByteStream and Capabilities from
//! the store, and Execute and WaitExecution passed on to bb-scheduler with buck2's RequestMetadata, whose
//! tool_invocation_id the scheduler shares the worker out by.

use std::{collections::HashMap, pin::Pin, sync::Arc, sync::Mutex, time::Duration};

use prost::Message as _;
use tokio::{io::AsyncReadExt, io::AsyncSeekExt, net::TcpListener, sync::mpsc};
use tokio_stream::{Stream, StreamExt, wrappers::ReceiverStream, wrappers::TcpListenerStream};
use tonic::{
    Request, Response, Status, Streaming,
    transport::{Channel, Endpoint},
};

use crate::{
    key::Key,
    metrics::Metrics,
    proto::{
        build::bazel::semver::SemVer,
        google::{bytestream, longrunning, rpc},
        re, relay,
    },
    store::{Store, Upload},
};

/// The largest message either side may send, and so the most a batch may hold.
pub const MAX_MESSAGE: usize = 64 << 20;
/// The most of a blob one ByteStream ReadResponse carries.
const READ_CHUNK: usize = 1 << 20;
/// The most a preload sends, before compression, unless the relay asks for less.
pub const MAX_PRELOAD: u64 = 256 << 20;
/// The most of a result's Trees that come with a relay's GetActionResult.
const RESULT_BLOBS: u64 = 1 << 20;
/// About how much of a preload goes in one message.
const PRELOAD_MESSAGE: u64 = 4 << 20;
/// The header that carries buck2's RequestMetadata.
const REQUEST_METADATA: &str = "build.bazel.remote.execution.v2.requestmetadata-bin";

type Answer<T> = Result<Response<T>, Status>;
type Stream_<T> = Pin<Box<dyn Stream<Item = Result<T, Status>> + Send>>;

/// Serves the store, and passes executions to the scheduler at `scheduler` (such as `http://127.0.0.1:8982`), on
/// `listener` until the process ends.
pub async fn serve(
    listener: TcpListener,
    store: Arc<Store>,
    scheduler: Option<String>,
) -> Result<(), tonic::transport::Error> {
    let scheduler = match scheduler {
        Some(address) => Some(
            Endpoint::from_shared(address)?
                .initial_stream_window_size(8 << 20)
                .initial_connection_window_size(16 << 20)
                .http2_keep_alive_interval(Duration::from_secs(30))
                .connect_lazy(),
        ),
        None => None,
    };
    let services = Services {
        store,
        scheduler,
        partial: Arc::new(Mutex::new(HashMap::new())),
    };
    tonic::transport::Server::builder()
        // A relay carries a whole build's calls on one connection, through its tunnel (scripts/internal/re-relay):
        // hyper's default of 200 at once queued a cache-warm build's thousands of lookups behind each other, at a
        // round trip each.
        .max_concurrent_streams(4096)
        .initial_stream_window_size(8 << 20)
        .initial_connection_window_size(16 << 20)
        .add_service(
            re::content_addressable_storage_server::ContentAddressableStorageServer::new(
                services.clone(),
            )
            .max_decoding_message_size(MAX_MESSAGE)
            .max_encoding_message_size(MAX_MESSAGE),
        )
        .add_service(
            re::action_cache_server::ActionCacheServer::new(services.clone())
                .max_decoding_message_size(MAX_MESSAGE)
                .max_encoding_message_size(MAX_MESSAGE),
        )
        .add_service(re::capabilities_server::CapabilitiesServer::new(
            services.clone(),
        ))
        .add_service(
            re::execution_server::ExecutionServer::new(services.clone())
                .max_decoding_message_size(MAX_MESSAGE)
                .max_encoding_message_size(MAX_MESSAGE),
        )
        // Compressed for a relay that accepts it: a preload is tens of megabytes of Trees and results.
        .add_service(
            relay::relay_server::RelayServer::new(services.clone())
                .max_decoding_message_size(MAX_MESSAGE)
                .max_encoding_message_size(MAX_MESSAGE)
                .send_compressed(tonic::codec::CompressionEncoding::Gzip)
                .accept_compressed(tonic::codec::CompressionEncoding::Gzip),
        )
        .add_service(
            bytestream::byte_stream_server::ByteStreamServer::new(services)
                .max_decoding_message_size(MAX_MESSAGE)
                .max_encoding_message_size(MAX_MESSAGE),
        )
        .serve_with_incoming(TcpListenerStream::new(listener))
        .await
}

#[derive(Clone)]
struct Services {
    store: Arc<Store>,
    scheduler: Option<Channel>,
    /// ByteStream writes that broke off, by resource name, to go on from where they got to.
    partial: Arc<Mutex<HashMap<String, Upload>>>,
}

/// The status of one blob of a batch.
fn status(code: tonic::Code, message: impl Into<String>) -> Option<rpc::Status> {
    Some(rpc::Status {
        code: code as i32,
        message: message.into(),
        details: Vec::new(),
    })
}

fn ok() -> Option<rpc::Status> {
    status(tonic::Code::Ok, "")
}

#[tonic::async_trait]
impl re::content_addressable_storage_server::ContentAddressableStorage for Services {
    async fn find_missing_blobs(
        &self,
        request: Request<re::FindMissingBlobsRequest>,
    ) -> Answer<re::FindMissingBlobsResponse> {
        let keys = request
            .get_ref()
            .blob_digests
            .iter()
            .map(Key::from_digest)
            .collect::<Result<Vec<_>, _>>()?;
        let missing = self.store.find_missing(&keys);
        Ok(Response::new(re::FindMissingBlobsResponse {
            missing_blob_digests: missing.iter().map(Key::digest).collect(),
        }))
    }

    async fn batch_update_blobs(
        &self,
        request: Request<re::BatchUpdateBlobsRequest>,
    ) -> Answer<re::BatchUpdateBlobsResponse> {
        let mut responses = Vec::new();
        for blob in request.into_inner().requests {
            if blob.compressor != re::compressor::Value::Identity as i32 {
                responses.push(re::batch_update_blobs_response::Response {
                    digest: blob.digest,
                    status: status(tonic::Code::InvalidArgument, "blobs are sent uncompressed"),
                });
                continue;
            }
            let result = match Key::from_option(blob.digest.as_ref()) {
                Ok(key) => self.store.write(key, &blob.data).await,
                Err(error) => Err(error),
            };
            responses.push(re::batch_update_blobs_response::Response {
                digest: blob.digest,
                status: match result {
                    Ok(()) => ok(),
                    Err(error) => status(error.code(), error.message()),
                },
            });
        }
        Ok(Response::new(re::BatchUpdateBlobsResponse { responses }))
    }

    async fn batch_read_blobs(
        &self,
        request: Request<re::BatchReadBlobsRequest>,
    ) -> Answer<re::BatchReadBlobsResponse> {
        let mut responses = Vec::new();
        for digest in request.into_inner().digests {
            let found = match Key::from_digest(&digest) {
                Ok(key) => self
                    .store
                    .read(&key)
                    .await
                    .ok_or_else(|| Status::not_found("not held")),
                Err(error) => Err(error),
            };
            responses.push(match found {
                Ok(data) => re::batch_read_blobs_response::Response {
                    digest: Some(digest),
                    data,
                    compressor: re::compressor::Value::Identity as i32,
                    status: ok(),
                },
                Err(error) => re::batch_read_blobs_response::Response {
                    digest: Some(digest),
                    data: Vec::new(),
                    compressor: re::compressor::Value::Identity as i32,
                    status: status(error.code(), error.message()),
                },
            });
        }
        Ok(Response::new(re::BatchReadBlobsResponse { responses }))
    }

    type GetTreeStream = Stream_<re::GetTreeResponse>;

    async fn get_tree(&self, request: Request<re::GetTreeRequest>) -> Answer<Self::GetTreeStream> {
        let root = Key::from_option(request.get_ref().root_digest.as_ref())?;
        let directories = self.store.tree(root).await?;
        let pages: Vec<Result<re::GetTreeResponse, Status>> = directories
            .chunks(1000)
            .map(|page| {
                Ok(re::GetTreeResponse {
                    directories: page.to_vec(),
                    next_page_token: String::new(),
                })
            })
            .collect();
        Ok(Response::new(Box::pin(tokio_stream::iter(pages))))
    }

    async fn split_blob(&self, _: Request<re::SplitBlobRequest>) -> Answer<re::SplitBlobResponse> {
        Err(Status::unimplemented("blobs are not stored as chunks"))
    }

    type GetChunkMappingStream = Stream_<re::GetChunkMappingResponse>;

    async fn get_chunk_mapping(
        &self,
        _: Request<re::GetChunkMappingRequest>,
    ) -> Answer<Self::GetChunkMappingStream> {
        Err(Status::unimplemented("blobs are not stored as chunks"))
    }

    async fn splice_blob(
        &self,
        _: Request<re::SpliceBlobRequest>,
    ) -> Answer<re::SpliceBlobResponse> {
        Err(Status::unimplemented("blobs are not stored as chunks"))
    }

    async fn register_chunk_mapping(
        &self,
        _: Request<Streaming<re::RegisterChunkMappingRequest>>,
    ) -> Answer<re::RegisterChunkMappingResponse> {
        Err(Status::unimplemented("blobs are not stored as chunks"))
    }
}

#[tonic::async_trait]
impl re::action_cache_server::ActionCache for Services {
    async fn get_action_result(
        &self,
        request: Request<re::GetActionResultRequest>,
    ) -> Answer<re::ActionResult> {
        let action = Key::from_option(request.get_ref().action_digest.as_ref())?;
        match self.store.get_result(&action).await {
            Some(result) => Ok(Response::new(result)),
            None => Err(Status::not_found("no result")),
        }
    }

    async fn update_action_result(
        &self,
        request: Request<re::UpdateActionResultRequest>,
    ) -> Answer<re::ActionResult> {
        let request = request.into_inner();
        let action = Key::from_option(request.action_digest.as_ref())?;
        let result = request
            .action_result
            .ok_or_else(|| Status::invalid_argument("no action result"))?;
        self.store.put_result(action, &result).await?;
        Ok(Response::new(result))
    }
}

#[tonic::async_trait]
impl re::capabilities_server::Capabilities for Services {
    async fn get_capabilities(
        &self,
        _: Request<re::GetCapabilitiesRequest>,
    ) -> Answer<re::ServerCapabilities> {
        let sha256 = re::digest_function::Value::Sha256 as i32;
        let version = |minor| {
            Some(SemVer {
                major: 2,
                minor,
                patch: 0,
                prerelease: String::new(),
            })
        };
        Ok(Response::new(re::ServerCapabilities {
            cache_capabilities: Some(re::CacheCapabilities {
                digest_functions: vec![sha256],
                action_cache_update_capabilities: Some(re::ActionCacheUpdateCapabilities {
                    update_enabled: true,
                }),
                max_batch_total_size_bytes: MAX_MESSAGE as i64,
                symlink_absolute_path_strategy: re::symlink_absolute_path_strategy::Value::Allowed
                    as i32,
                ..Default::default()
            }),
            execution_capabilities: Some(re::ExecutionCapabilities {
                digest_function: sha256,
                exec_enabled: self.scheduler.is_some(),
                digest_functions: vec![sha256],
                ..Default::default()
            }),
            low_api_version: version(0),
            high_api_version: version(3),
            ..Default::default()
        }))
    }
}

impl Services {
    fn scheduler(&self) -> Result<re::execution_client::ExecutionClient<Channel>, Status> {
        let channel = self
            .scheduler
            .clone()
            .ok_or_else(|| Status::unimplemented("this server runs no actions"))?;
        Ok(re::execution_client::ExecutionClient::new(channel)
            .max_decoding_message_size(MAX_MESSAGE)
            .max_encoding_message_size(MAX_MESSAGE))
    }

    /// The scheduler's Operations as they come, marking the outputs of each finished one's result used.
    fn relay(
        &self,
        operations: Streaming<longrunning::Operation>,
    ) -> Stream_<longrunning::Operation> {
        let store = self.store.clone();
        Box::pin(operations.map(move |operation| {
            let operation = operation?;
            if operation.done {
                vouch(&store, &operation);
            }
            Ok(operation)
        }))
    }
}

/// Passes the RequestMetadata a client sent on with a request to the scheduler.
fn forward<T>(incoming: &Request<impl Sized>, message: T) -> Request<T> {
    let mut request = Request::new(message);
    if let Some(value) = incoming.metadata().get_bin(REQUEST_METADATA) {
        request
            .metadata_mut()
            .insert_bin(REQUEST_METADATA, value.clone());
    }
    request
}

/// Marks the outputs of the result a finished Operation carries used: the client now believes them held.
fn vouch(store: &Store, operation: &longrunning::Operation) {
    let Some(longrunning::operation::Result::Response(any)) = &operation.result else {
        return;
    };
    let Ok(response) = re::ExecuteResponse::decode(any.value.as_slice()) else {
        return;
    };
    let Some(result) = &response.result else {
        return;
    };
    let action = operation
        .metadata
        .as_ref()
        .and_then(|metadata| re::ExecuteOperationMetadata::decode(metadata.value.as_slice()).ok())
        .and_then(|metadata| metadata.action_digest)
        .and_then(|digest| Key::from_digest(&digest).ok());
    store.vouch_result(action.as_ref(), result);
}

#[tonic::async_trait]
impl re::execution_server::Execution for Services {
    type ExecuteStream = Stream_<longrunning::Operation>;

    async fn execute(&self, request: Request<re::ExecuteRequest>) -> Answer<Self::ExecuteStream> {
        let forwarded = forward(&request, request.get_ref().clone());
        let operations = self.scheduler()?.execute(forwarded).await?.into_inner();
        Ok(Response::new(self.relay(operations)))
    }

    type WaitExecutionStream = Stream_<longrunning::Operation>;

    async fn wait_execution(
        &self,
        request: Request<re::WaitExecutionRequest>,
    ) -> Answer<Self::WaitExecutionStream> {
        let forwarded = forward(&request, request.get_ref().clone());
        let operations = self
            .scheduler()?
            .wait_execution(forwarded)
            .await?
            .into_inner();
        Ok(Response::new(self.relay(operations)))
    }
}

#[tonic::async_trait]
impl relay::relay_server::Relay for Services {
    async fn get_action_result(
        &self,
        request: Request<re::GetActionResultRequest>,
    ) -> Answer<relay::ResultWithBlobs> {
        let action = Key::from_option(request.get_ref().action_digest.as_ref())?;
        let found = self
            .store
            .result_with_blobs(&action, true, &mut RESULT_BLOBS.clone())
            .await;
        let metrics = &self.store.metrics;
        match found {
            Some(answer) => {
                Metrics::add(&metrics.results_hit, 1);
                Ok(Response::new(answer))
            }
            None => {
                Metrics::add(&metrics.results_missed, 1);
                Err(Status::not_found("no result"))
            }
        }
    }

    type PreloadStream = Stream_<relay::PreloadResponse>;

    async fn preload(
        &self,
        request: Request<relay::PreloadRequest>,
    ) -> Answer<Self::PreloadStream> {
        let mut left = match u64::try_from(request.get_ref().max_bytes) {
            Ok(0) | Err(_) => MAX_PRELOAD,
            Ok(asked) => asked.min(MAX_PRELOAD),
        };
        let store = self.store.clone();
        let (sender, receiver) = mpsc::channel(2);
        tokio::spawn(async move {
            Metrics::add(&store.metrics.preloads, 1);
            let mut message = relay::PreloadResponse::default();
            let mut size = 0;
            for action in store.preloaded() {
                let Some(found) = store
                    .result_with_blobs(&action, false, &mut RESULT_BLOBS.clone())
                    .await
                else {
                    continue;
                };
                let length = found.encoded_len() as u64;
                if length > left {
                    break;
                }
                left -= length;
                size += length;
                message.results.push(found);
                Metrics::add(&store.metrics.preloaded_results, 1);
                Metrics::add(&store.metrics.preloaded_bytes, length);
                if size >= PRELOAD_MESSAGE {
                    size = 0;
                    if sender.send(Ok(std::mem::take(&mut message))).await.is_err() {
                        return;
                    }
                }
            }
            if !message.results.is_empty() {
                let _ = sender.send(Ok(message)).await;
            }
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(receiver))))
    }
}

/// The blob a ByteStream resource name names: `[INSTANCE/]blobs/HASH/SIZE[/...]` to read, or
/// `[INSTANCE/]uploads/UUID/blobs/HASH/SIZE[/...]` to write.
fn resource_key(name: &str) -> Result<Key, Status> {
    let parts: Vec<&str> = name.split('/').collect();
    let at = parts
        .iter()
        .position(|part| *part == "blobs" || *part == "compressed-blobs")
        .ok_or_else(|| Status::invalid_argument(format!("{name:?} names no blob")))?;
    if parts[at] == "compressed-blobs" {
        return Err(Status::unimplemented("blobs are sent uncompressed"));
    }
    let (Some(hash), Some(size)) = (parts.get(at + 1), parts.get(at + 2)) else {
        return Err(Status::invalid_argument(format!("{name:?} names no blob")));
    };
    let size = size
        .parse()
        .map_err(|_| Status::invalid_argument(format!("{name:?} names no size")))?;
    Key::parse(hash, size)
}

#[tonic::async_trait]
impl bytestream::byte_stream_server::ByteStream for Services {
    type ReadStream = Stream_<bytestream::ReadResponse>;

    async fn read(&self, request: Request<bytestream::ReadRequest>) -> Answer<Self::ReadStream> {
        let request = request.into_inner();
        let key = resource_key(&request.resource_name)?;
        let offset = u64::try_from(request.read_offset)
            .map_err(|_| Status::out_of_range("a negative offset"))?;
        if offset > key.size {
            return Err(Status::out_of_range("past the blob's end"));
        }
        let limit = match request.read_limit {
            0 => key.size - offset,
            limit => u64::try_from(limit)
                .map_err(|_| Status::invalid_argument("a negative limit"))?
                .min(key.size - offset),
        };
        if key.is_empty_blob() {
            return Ok(Response::new(Box::pin(tokio_stream::iter([Ok(
                bytestream::ReadResponse { data: Vec::new() },
            )]))));
        }
        let mut file = self
            .store
            .open_blob(&key)
            .await
            .ok_or_else(|| Status::not_found("not held"))?;
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|error| Status::internal(error.to_string()))?;
        let (sender, receiver) = mpsc::channel(4);
        let store = self.store.clone();
        tokio::spawn(async move {
            let mut left = limit;
            while left > 0 {
                let mut data = vec![0; left.min(READ_CHUNK as u64) as usize];
                if let Err(error) = file.read_exact(&mut data).await {
                    let _ = sender.send(Err(Status::internal(error.to_string()))).await;
                    return;
                }
                left -= data.len() as u64;
                Metrics::add(&store.metrics.read_bytes, data.len() as u64);
                if sender
                    .send(Ok(bytestream::ReadResponse { data }))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(receiver))))
    }

    async fn write(
        &self,
        request: Request<Streaming<bytestream::WriteRequest>>,
    ) -> Answer<bytestream::WriteResponse> {
        let mut requests = request.into_inner();
        let mut first = requests
            .message()
            .await?
            .ok_or_else(|| Status::invalid_argument("no write request"))?;
        let name = first.resource_name.clone();
        let key = resource_key(&name)?;
        let done = |committed: u64| {
            Ok(Response::new(bytestream::WriteResponse {
                committed_size: committed as i64,
            }))
        };
        if self.store.has(&key) {
            self.store.use_blobs([&key]);
            return done(key.size);
        }
        let resumed = self.partial.lock().expect("partial").remove(&name);
        let mut upload = match resumed {
            Some(upload)
                if first.write_offset > 0 && upload.written == first.write_offset as u64 =>
            {
                upload
            }
            Some(upload) => {
                upload.abandon().await;
                self.store.upload().await?
            }
            None => self.store.upload().await?,
        };
        if upload.written != first.write_offset as u64 {
            upload.abandon().await;
            return Err(Status::invalid_argument(format!(
                "writing {name:?} from {}, which is not where it got to",
                first.write_offset
            )));
        }
        loop {
            if let Err(error) = upload.append(&std::mem::take(&mut first.data)).await {
                upload.abandon().await;
                return Err(error);
            }
            if first.finish_write {
                upload.finish(&self.store, key).await?;
                return done(key.size);
            }
            let error = match requests.message().await {
                Ok(Some(next)) => {
                    first = next;
                    continue;
                }
                Ok(None) => Status::invalid_argument("the write ended without finishing"),
                Err(error) => error,
            };
            // Kept for the client to go on from where it got to.
            let mut partial = self.partial.lock().expect("partial");
            if partial.len() >= 256
                && let Some(oldest) = partial.keys().next().cloned()
            {
                drop(partial.remove(&oldest));
            }
            partial.insert(name, upload);
            return Err(error);
        }
    }

    async fn query_write_status(
        &self,
        request: Request<bytestream::QueryWriteStatusRequest>,
    ) -> Answer<bytestream::QueryWriteStatusResponse> {
        let name = request.into_inner().resource_name;
        let key = resource_key(&name)?;
        if self.store.has(&key) {
            return Ok(Response::new(bytestream::QueryWriteStatusResponse {
                committed_size: key.size as i64,
                complete: true,
            }));
        }
        let written = self
            .partial
            .lock()
            .expect("partial")
            .get(&name)
            .map_or(0, |upload| upload.written);
        Ok(Response::new(bytestream::QueryWriteStatusResponse {
            committed_size: written as i64,
            complete: false,
        }))
    }
}
