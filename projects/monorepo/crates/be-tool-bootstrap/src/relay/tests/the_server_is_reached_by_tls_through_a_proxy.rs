use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};

use super::*;
use crate::relay::upstream::{Outer, Proxy, tls_connector};

/// Made for this test alone: a certificate authority, whose key nobody kept, and what it signed for localhost.
const AUTHORITY: &[u8] = b"\
-----BEGIN CERTIFICATE-----
MIIBjTCCATOgAwIBAgIUJtqmwrRiR9rm89jSNSBW76f+zfkwCgYIKoZIzj0EAwIw
GzEZMBcGA1UEAwwQcmUtcmVsYXkgdGVzdCBDQTAgFw0yNjEyMzAyMzQzNTJaGA8y
MTI2MTIwNjIzNDM1MlowGzEZMBcGA1UEAwwQcmUtcmVsYXkgdGVzdCBDQTBZMBMG
ByqGSM49AgEGCCqGSM49AwEHA0IABIbVjI+ITYFUaF6aHtv2z3qMQ/LZ0/7csn86
/bgTKPejC37VMZVV3s3ot1AHpVgB70+ETSt9TIAiYv5V3bjNqZCjUzBRMB0GA1Ud
DgQWBBR2AyTJCxH3pWvUUpQPf7mWbUo9FjAfBgNVHSMEGDAWgBR2AyTJCxH3pWvU
UpQPf7mWbUo9FjAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCIQDa
JFxul96JIbjUoJM6sqn3gXAAtdaBxwASU3+4OOJzZgIgYQvodvNqENF9mQFXqe/w
sRXc29UYo9eQKHTMiYIlbRY=
-----END CERTIFICATE-----
";
const CERTIFICATE: &[u8] = b"\
-----BEGIN CERTIFICATE-----
MIIBljCCATygAwIBAgIULdide2yBmfXiifj1c8hn6k4XAkwwCgYIKoZIzj0EAwIw
GzEZMBcGA1UEAwwQcmUtcmVsYXkgdGVzdCBDQTAgFw0yNjEyMzAyMzQzNTJaGA8y
MTI2MTIwNjIzNDM1MlowFDESMBAGA1UEAwwJbG9jYWxob3N0MFkwEwYHKoZIzj0C
AQYIKoZIzj0DAQcDQgAEl/RHWwUXcWjI8AWocLx5VDXhfpvApcR6aN8bBNaCDnnI
08uFC7VmU0SZOmmwyGWdZTP1Mc3iBtWO27GI/GLshKNjMGEwFAYDVR0RBA0wC4IJ
bG9jYWxob3N0MAkGA1UdEwQCMAAwHQYDVR0OBBYEFBY4cXQgNwoQdKxJ+e5Ai6e7
RBUdMB8GA1UdIwQYMBaAFHYDJMkLEfela9RSlA9/uZZtSj0WMAoGCCqGSM49BAMC
A0gAMEUCIGsV/HcjFG/Kpts+kNw8h0RXG/kSiH3+Dtn3WGe9O3wIAiEAjTTCJ5IZ
6Fg0DZCunuPwOym00a+UmXiCe0VRQZWVRS4=
-----END CERTIFICATE-----
";
const KEY: &[u8] = b"\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgwbFQPYVcvWkpBzED
i5Ar7iC4iQ06yfKZCrgaU2R2iYChRANCAASX9EdbBRdxaMjwBahwvHlUNeF+m8Cl
xHpo3xsE1oIOecjTy4ULtWZTRJk6abDIZZ1lM/UxzeIG1Y7bsYj8YuyE
-----END PRIVATE KEY-----
";

fn authority() -> Vec<CertificateDer<'static>> {
    vec![CertificateDer::from_pem_slice(AUTHORITY).unwrap()]
}

fn acceptor() -> tokio_rustls::TlsAcceptor {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(CERTIFICATE).unwrap()],
            PrivateKeyDer::from_pem_slice(KEY).unwrap(),
        )
        .unwrap();
    tokio_rustls::TlsAcceptor::from(Arc::new(config))
}

async fn head(stream: &mut (impl AsyncRead + Unpin)) -> String {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.unwrap());
    }
    String::from_utf8(head).unwrap()
}

/// Joins a client to the server it asks for, if it says who it is.
async fn proxy(mut client: impl AsyncRead + AsyncWrite + Unpin, server: String) {
    let asked = head(&mut client).await;
    assert!(
        asked.starts_with(&format!("CONNECT {server} HTTP/1.1\r\n")),
        "{asked}"
    );
    // user:secret
    if !asked.contains("\r\nProxy-Authorization: Basic dXNlcjpzZWNyZXQ=\r\n") {
        let refusal = b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n";
        client.write_all(refusal).await.unwrap();
        client.flush().await.unwrap();
        return;
    }
    let mut server = TcpStream::connect(server).await.unwrap();
    client.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
    client.flush().await.unwrap();
    let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
}

#[tokio::test]
async fn the_server_is_reached_by_tls_through_a_proxy() {
    let listener = TcpListener::bind("localhost:0").await.unwrap();
    let server = format!("localhost:{}", listener.local_addr().unwrap().port());
    tokio::spawn(async move {
        while let Ok((connection, _)) = listener.accept().await {
            // One that trusts nobody here hangs up.
            let Ok(mut connection) = acceptor().accept(connection).await else {
                continue;
            };
            assert!(
                head(&mut connection)
                    .await
                    .starts_with("GET /asked HTTP/1.1\r\n")
            );
            let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\nanswered";
            connection.write_all(answer).await.unwrap();
            connection.flush().await.unwrap();
        }
    });
    let mut proxies = Vec::new();
    for tls in [None, Some(acceptor())] {
        let listener = TcpListener::bind("localhost:0").await.unwrap();
        proxies.push(format!(
            "localhost:{}",
            listener.local_addr().unwrap().port()
        ));
        let server = server.clone();
        tokio::spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                match &tls {
                    None => drop(tokio::spawn(proxy(client, server.clone()))),
                    Some(tls) => {
                        let client = tls.accept(client).await.unwrap();
                        drop(tokio::spawn(proxy(client, server.clone())));
                    }
                }
            }
        });
    }
    let trusting = || tls_connector(authority()).unwrap();
    let through = |address: &str, credentials: &str, tls| {
        let authorization = Some(format!("Basic {credentials}"));
        Some(Proxy {
            address: address.to_owned(),
            authorization,
            tls,
        })
    };
    let ask = async |proxy, connector| {
        let outer = Outer::through(&server, proxy, connector);
        let request = http::Request::get(outer.url("/asked"))
            .body(RelayBody::empty())
            .unwrap();
        let answer = outer.request(request).await?.into_body().collect().await;
        Ok::<_, String>(answer.unwrap().to_bytes())
    };

    let known = "dXNlcjpzZWNyZXQ=";
    let answered = Ok(Bytes::from_static(b"answered"));
    assert_eq!(ask(None, trusting()).await, answered);
    assert_eq!(
        ask(through(&proxies[0], known, None), trusting()).await,
        answered
    );
    let by_tls = through(&proxies[1], known, Some(trusting()));
    assert_eq!(ask(by_tls, trusting()).await, answered);

    let untrusting = tls_connector(Vec::new()).unwrap();
    let error = ask(None, untrusting).await.unwrap_err();
    assert!(error.starts_with("TLS with localhost: "), "{error}");
    let error = ask(through(&proxies[0], "dXNlcjpndWVzcw==", None), trusting()).await;
    let error = error.unwrap_err();
    assert!(error.contains("407") && !error.contains("Basic"), "{error}");
}
