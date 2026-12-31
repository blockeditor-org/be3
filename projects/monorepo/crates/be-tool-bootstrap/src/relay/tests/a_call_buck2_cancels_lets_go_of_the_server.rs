use tokio::sync::mpsc;

use super::*;
use crate::relay::forward::Answer;

/// A server whose answers begin and then say nothing, or never begin.
struct Silent {
    begins: Mutex<Vec<UpResponse>>,
    /// Held by each call it never answers.
    waiting: mpsc::Sender<()>,
}

impl Upstream for Silent {
    fn send(self: Arc<Self>, _: UpRequest) -> BoxFuture<Result<UpResponse, String>> {
        let begun = self.begins.lock().unwrap().pop();
        let waiting = self.waiting.clone();
        Box::pin(async move {
            match begun {
                Some(response) => Ok(response),
                None => {
                    waiting.send(()).await.unwrap();
                    std::future::pending().await
                }
            }
        })
    }
}

async fn execute(server: &Arc<Silent>) -> Answer {
    let (cas, _) = cache_holding(&[]);
    let relay = Relay {
        upstream: server.clone(),
        results: ActionResults::new(Arc::clone(&cas)),
        cas,
    };
    let body = read_body(RelayBody::data(execute_request(&digest("a", 1))));
    relay.relay(EXECUTE_PATH, &HeaderMap::new(), body).await.0
}

fn answering(body: RelayBody) -> UpResponse {
    UpResponse {
        headers: HeaderMap::new(),
        body: read_body(body),
    }
}

/// An action can run for an hour without a word, and the server runs it for as long as anyone asks for it.
#[tokio::test]
async fn a_call_buck2_cancels_lets_go_of_the_server() {
    // While the server's answer is silent.
    let (running, body) = RelayBody::channel(1);
    let (waiting, _) = mpsc::channel(1);
    let server = Arc::new(Silent {
        begins: Mutex::new(vec![answering(body)]),
        waiting,
    });
    drop(execute(&server).await);
    let let_go = tokio::time::timeout(Duration::from_secs(10), running.closed()).await;
    assert!(let_go.is_ok(), "the answer is still read");

    // While a call that broke off is made again.
    let (waiting, mut asked) = mpsc::channel(1);
    let broken_off = RelayBody::data(Bytes::from_static(b"\0"));
    let server = Arc::new(Silent {
        begins: Mutex::new(vec![answering(broken_off)]),
        waiting,
    });
    let answer = execute(&server).await;
    drop(server);
    asked.recv().await.unwrap();
    drop(answer);
    let let_go = tokio::time::timeout(Duration::from_secs(10), asked.recv()).await;
    assert_eq!(let_go, Ok(None), "the call is still made");
}
