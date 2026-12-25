use super::*;

/// A server that answers `body` gzipped, once asked to.
fn gzipped(body: Vec<u8>) -> u16 {
    serve_once(move |head| {
        assert_eq!(
            head.lines()
                .filter(|line| line.starts_with("accept-encoding:"))
                .collect::<Vec<_>>(),
            ["accept-encoding: gzip"],
            "the request says what it unpacks, whatever the app asked for"
        );
        let mut packed = Vec::new();
        flate2::read::GzEncoder::new(&body[..], flate2::Compression::fast())
            .read_to_end(&mut packed)
            .expect("the body packs");
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n",
            packed.len()
        );
        [head.into_bytes(), packed].concat()
    })
}

#[test]
fn a_request_asks_for_gzip_and_answers_the_body_unpacked_up_to_its_limit() {
    let asked = |port, limit| {
        let mut asked = request(port, limit);
        asked.headers.push(Header {
            name: "Accept-Encoding".to_owned(),
            value: "br".to_owned(),
        });
        asked
    };
    let long = vec![7u8; 1 << 20];
    let answered = fetched(asked(gzipped(long.clone()), 1 << 20)).expect("the request is answered");
    assert!(answered.body == long, "the body comes unpacked");
    assert!(
        answered.headers.iter().any(|header| {
            header.name.eq_ignore_ascii_case("content-encoding") && header.value == "gzip"
        }),
        "beside the headers the server sent"
    );
    assert_eq!(
        fetched(asked(gzipped(long), (1 << 20) - 1)).map(|answered| answered.status),
        Err(Failure::TooLarge),
        "a small answer that unpacks past the limit is not read"
    );

    // Bytes that do not pack are sent a little longer than they are.
    let mut state = 1u64;
    let noise: Vec<u8> = std::iter::repeat_with(|| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 56) as u8
    })
    .take(100_000)
    .collect();
    let answered = fetched(asked(gzipped(noise.clone()), 100_000)).expect("within the limit");
    assert!(answered.body == noise);

    // A part of a file is that part of it as it is, not of what it packs to.
    let port = serve_once(|head| {
        assert!(head.contains("accept-encoding: identity"));
        b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\n\r\npart".to_vec()
    });
    let mut part = request(port, 1024);
    part.headers.push(Header {
        name: "Range".to_owned(),
        value: "bytes=0-3".to_owned(),
    });
    assert_eq!(fetched(part).map(|part| part.body), Ok(b"part".to_vec()));
}
