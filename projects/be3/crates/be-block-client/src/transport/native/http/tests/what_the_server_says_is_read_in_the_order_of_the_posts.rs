use super::*;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    net::{TcpListener, TcpStream},
};

/// The number of the post that arrives on `line`, and the frames it carries.
async fn arrives(line: &mut BufReader<TcpStream>) -> (Option<u64>, Vec<Vec<u8>>) {
    let (mut number, mut length) = (None, 0);
    loop {
        let mut head = String::new();
        line.read_line(&mut head).await.unwrap();
        if head.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = head.split_once(": ") {
            match name {
                POST_HEADER => number = Some(value.trim().parse().unwrap()),
                "Content-Length" => length = value.trim().parse().unwrap(),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length];
    line.read_exact(&mut body).await.unwrap();
    (number, frames(&body).unwrap())
}

async fn answers(line: &mut BufReader<TcpStream>, said: &[u8]) {
    let body = framed(said);
    let head = format!(
        "HTTP/1.1 200 OK\r\n{SESSION_HEADER}: one\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    line.write_all(head.as_bytes()).await.unwrap();
    line.write_all(&body).await.unwrap();
    line.flush().await.unwrap();
}

async fn says(heard: &mut mpsc::UnboundedReceiver<Frame>) -> Vec<u8> {
    match heard.recv().await {
        Some(Frame::Binary(frame)) => frame,
        _ => panic!("the connection said nothing"),
    }
}

/// The answer to frames that went past a held post comes before the held one's here, which the server
/// gave first.
#[tokio::test]
async fn what_the_server_says_is_read_in_the_order_of_the_posts() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (sending, mut heard) = connect(&url, None).await.unwrap();
    let mut line = BufReader::new(listener.accept().await.unwrap().0);
    sending.send(b"greeting".to_vec()).unwrap();
    assert_eq!(arrives(&mut line).await, (None, vec![b"greeting".to_vec()]));
    answers(&mut line, b"welcome").await;
    assert_eq!(says(&mut heard).await, b"welcome");

    // With nothing to send, an empty post waits on a connection of its own.
    let mut holding = BufReader::new(listener.accept().await.unwrap().0);
    let (held, empty) = arrives(&mut holding).await;
    assert!(empty.is_empty());

    sending.send(b"question".to_vec()).unwrap();
    let (next, asked) = arrives(&mut line).await;
    assert_eq!(asked, [b"question".to_vec()]);
    assert!(next > held);
    answers(&mut line, b"second").await;
    answers(&mut holding, b"first").await;
    assert_eq!(says(&mut heard).await, b"first");
    assert_eq!(says(&mut heard).await, b"second");

    // And it holds one again.
    let (again, empty) = arrives(&mut holding).await;
    assert!(again > next && empty.is_empty());
}
