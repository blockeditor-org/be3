use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use super::*;

const MESSAGES: usize = 64;
const EACH: usize = 1 << 20;

static HELD: AtomicUsize = AtomicUsize::new(0);

/// Counts the bytes the tests' process holds.
struct Counting;

// unsafe(memory)
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HELD.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Reads each upload as it comes, and fails the first.
#[derive(Default)]
struct Server {
    sizes: Mutex<Vec<usize>>,
    most_held: AtomicUsize,
}

impl Upstream for Server {
    fn send(self: Arc<Self>, request: UpRequest) -> BoxFuture<Result<UpResponse, String>> {
        Box::pin(async move {
            let mut body = request.body.stream();
            let mut size = 0;
            while let Some(frame) = body.frame().await {
                let data = frame.unwrap().into_data().unwrap();
                self.most_held.fetch_max(HELD.load(Relaxed), Relaxed);
                size += data.len();
            }
            let mut sizes = self.sizes.lock().unwrap();
            sizes.push(size);
            if sizes.len() == 1 {
                return Err("the proxy answered 502".to_owned());
            }
            let committed = varint(Vec::new(), 1, (MESSAGES * EACH) as u64);
            Ok(Reply::messages(&[&committed], 0, &[]).response())
        })
    }
}

/// An upload waits outside the relay's memory, and is sent whole again when an attempt fails.
#[tokio::test]
async fn a_large_upload_is_not_held_in_memory() {
    let (sender, body) = RelayBody::channel(1);
    tokio::spawn(async move {
        for index in 0..MESSAGES {
            let name = format!("uploads/u/blobs/large/{}", MESSAGES * EACH);
            let message = bytes_field(Vec::new(), 1, name.as_bytes());
            let message = bytes_field(message, 4, &vec![index as u8; EACH]);
            let _ = sender.send(http_body::Frame::data(frame(&message))).await;
        }
    });
    let (cache, _) = cache_holding(&[]);
    let server = Arc::new(Server::default());
    let relay = Relay {
        upstream: server.clone(),
        cas: Arc::clone(&cache),
        results: ActionResults::new(Arc::clone(&cache)),
    };
    let before = HELD.load(Relaxed);
    let (answer, _) = relay
        .relay(WRITE_PATH, &HeaderMap::new(), read_body(body))
        .await;
    answer.into_body().collect().await.unwrap();

    let sizes = server.sizes.lock().unwrap().clone();
    assert_eq!(sizes.len(), 2);
    assert_eq!(sizes[0], sizes[1]);
    assert!(sizes[0] > MESSAGES * EACH, "sent {sizes:?} bytes");
    let held = server.most_held.load(Relaxed).saturating_sub(before);
    assert!(held < 16 * EACH, "held {held} bytes of the upload");
    assert!(cache.holds(&format!("large/{}", MESSAGES * EACH)));
}
