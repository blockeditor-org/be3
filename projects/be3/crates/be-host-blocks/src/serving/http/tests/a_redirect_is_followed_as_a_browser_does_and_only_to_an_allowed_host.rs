use super::*;

/// Each hop is checked before it is sent: a POST redirected by a 302 to another allowed host
/// arrives as a GET with no body and no token, and one redirected elsewhere is refused with
/// nothing sent there.
#[test]
fn a_redirect_is_followed_as_a_browser_does_and_only_to_an_allowed_host() {
    let hosts = ["api.test".to_owned(), "files.test".to_owned()];
    let asked = |path: &str, sent: &mut Vec<net::Request>| {
        let header = |name: &str, value: &str| Header {
            name: name.to_owned(),
            value: value.to_owned(),
        };
        let request = Request {
            method: "POST".to_owned(),
            url: format!("https://api.test/{path}"),
            headers: vec![
                header("Authorization", "Bearer token"),
                header("Content-Type", "text/plain"),
                header("X-Kept", "yes"),
            ],
            body: b"body".to_vec(),
        };
        pollster::block_on(follow(request, &hosts, async |request| {
            sent.push(request.clone());
            let location = match request.url.as_str() {
                "https://api.test/file" => Some("//files.test/a"),
                "https://files.test/a" => Some("b"),
                "https://api.test/away" => Some("https://elsewhere.test/"),
                "https://api.test/plain" => Some("http://api.test/"),
                "https://api.test/round" => Some("/round"),
                _ => None,
            };
            Ok(net::Response {
                url: request.url,
                status: if location.is_some() { 302 } else { 200 },
                headers: location
                    .map(|location| net::Header {
                        name: "location".to_owned(),
                        value: location.to_owned(),
                    })
                    .into_iter()
                    .collect(),
                body: b"answer".to_vec(),
            })
        }))
    };

    let mut sent = Vec::new();
    let (head, body) = asked("file", &mut sent).expect("it is answered");
    assert_eq!((head.status, body.as_slice()), (200, b"answer".as_slice()));
    let urls: Vec<&str> = sent.iter().map(|request| request.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://api.test/file",
            "https://files.test/a",
            "https://files.test/b"
        ]
    );
    assert_eq!(sent[0].headers.len(), 3, "the first is sent as asked");
    let last = &sent[2];
    assert_eq!((last.method.as_str(), last.body.len()), ("GET", 0));
    let names: Vec<&str> = last.headers.iter().map(|sent| sent.name.as_str()).collect();
    assert_eq!(names, ["X-Kept"]);

    for path in ["away", "plain"] {
        let mut sent = Vec::new();
        assert!(matches!(asked(path, &mut sent), Err(Failure::Denied)));
        assert_eq!(sent.len(), 1, "nothing was sent where it led");
    }
    let mut sent = Vec::new();
    assert!(matches!(asked("round", &mut sent), Err(Failure::Failed(_))));
}
