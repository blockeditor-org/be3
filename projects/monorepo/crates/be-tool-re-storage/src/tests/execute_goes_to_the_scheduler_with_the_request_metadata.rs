use std::sync::Mutex;

use super::*;
use crate::proto::google::{longrunning, rpc};
use tokio_stream::StreamExt as _;

type Operations = std::pin::Pin<
    Box<dyn tokio_stream::Stream<Item = Result<longrunning::Operation, tonic::Status>> + Send>,
>;

/// A scheduler that answers every Execute with `answer` at once, and keeps the RequestMetadata it was sent.
struct Scheduler {
    answer: longrunning::Operation,
    metadata: Arc<Mutex<Vec<Vec<u8>>>>,
}

#[tonic::async_trait]
impl re::execution_server::Execution for Scheduler {
    type ExecuteStream = Operations;

    async fn execute(
        &self,
        request: tonic::Request<re::ExecuteRequest>,
    ) -> Result<tonic::Response<Operations>, tonic::Status> {
        let metadata = request
            .metadata()
            .get_bin("build.bazel.remote.execution.v2.requestmetadata-bin");
        self.metadata.lock().expect("metadata").push(
            metadata
                .map(|value| value.to_bytes().expect("bytes").to_vec())
                .unwrap_or_default(),
        );
        Ok(tonic::Response::new(Box::pin(tokio_stream::iter([Ok(
            self.answer.clone(),
        )]))))
    }

    type WaitExecutionStream = Operations;

    async fn wait_execution(
        &self,
        _: tonic::Request<re::WaitExecutionRequest>,
    ) -> Result<tonic::Response<Operations>, tonic::Status> {
        Err(tonic::Status::unimplemented("not here"))
    }
}

#[tokio::test]
async fn execute_goes_to_the_scheduler_with_the_request_metadata() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let store = open(dir.path(), &clock, 1 << 30, 0);
    let action = action(&store, &["true"]).await;
    let output = put(&store, b"an output").await;
    store
        .put_result(action, &result_with(output))
        .await
        .expect("stored");

    // The scheduler says the worker found an input missing, as bb-worker does, with the result of an earlier run.
    let missing = rpc::Status {
        code: tonic::Code::FailedPrecondition as i32,
        message: "an input is missing".to_owned(),
        details: vec![prost_types::Any {
            type_url: "type.googleapis.com/google.rpc.PreconditionFailure".to_owned(),
            value: vec![1, 2, 3],
        }],
    };
    let response = re::ExecuteResponse {
        result: Some(result_with(output)),
        status: Some(missing.clone()),
        ..Default::default()
    };
    let answer = longrunning::Operation {
        name: "operation".to_owned(),
        metadata: Some(prost_types::Any {
            type_url:
                "type.googleapis.com/build.bazel.remote.execution.v2.ExecuteOperationMetadata"
                    .to_owned(),
            value: re::ExecuteOperationMetadata {
                action_digest: Some(action.digest()),
                ..Default::default()
            }
            .encode_to_vec(),
        }),
        done: true,
        result: Some(longrunning::operation::Result::Response(prost_types::Any {
            type_url: "type.googleapis.com/build.bazel.remote.execution.v2.ExecuteResponse"
                .to_owned(),
            value: response.encode_to_vec(),
        })),
    };
    let metadata = Arc::new(Mutex::new(Vec::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let scheduler = format!("http://{}", listener.local_addr().expect("its address"));
    tokio::spawn(
        tonic::transport::Server::builder()
            .add_service(re::execution_server::ExecutionServer::new(Scheduler {
                answer: answer.clone(),
                metadata: metadata.clone(),
            }))
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener)),
    );
    let channel = serve(store.clone(), Some(scheduler)).await;

    clock.set(5000);
    let sent = re::RequestMetadata {
        tool_invocation_id: "a build".to_owned(),
        ..Default::default()
    }
    .encode_to_vec();
    let mut request = tonic::Request::new(re::ExecuteRequest {
        action_digest: Some(action.digest()),
        ..Default::default()
    });
    request.metadata_mut().insert_bin(
        "build.bazel.remote.execution.v2.requestmetadata-bin",
        tonic::metadata::MetadataValue::from_bytes(&sent),
    );
    let mut operations = re::execution_client::ExecutionClient::new(channel)
        .execute(request)
        .await
        .expect("passed on")
        .into_inner();
    let received = operations
        .next()
        .await
        .expect("an operation")
        .expect("not an error");
    assert_eq!(received, answer);
    assert_eq!(*metadata.lock().expect("metadata"), vec![sent]);
    // The client now believes the result's output held, so it counts as used when the scheduler answered.
    assert_eq!(
        store.state().window_bytes.iter().sum::<u64>(),
        crate::index::BLOCK
    );
}
