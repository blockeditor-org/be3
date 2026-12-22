use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr as _;
use std::sync::{Arc, Mutex};

use be_lib_build_id::{Metadata, ReleaseApps};
use ed25519_dalek::pkcs8::EncodePrivateKey as _;
use ed25519_dalek::{Signer as _, SigningKey};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio_rustls::rustls;
use x509_cert::builder::{Builder as _, CertificateBuilder, Profile};
use x509_cert::der::asn1::{BitString, OctetString};
use x509_cert::der::{Encode as _, EncodePem as _, pem::LineEnding};
use x509_cert::ext::pkix::{SubjectAltName, name::GeneralName};

use super::*;

const BUILD: &str = "test";

/// The mirror a deploy publishes to, on this machine: it serves a release's files under
/// `data/BUILD/web/` over HTTPS, and nothing else.
struct Mirror {
    url: String,
    /// Its certificate, which `be` trusts through `SSL_CERT_FILE`.
    certificate: String,
    /// The paths asked for, in order.
    asked: Arc<Mutex<Vec<String>>>,
    serving: tokio::task::JoinHandle<()>,
}

impl Mirror {
    async fn serve(release: PathBuf, hashes: PathBuf) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("https://{}", listener.local_addr().unwrap());
        let (config, certificate) = tls();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&asked);
        let file = Arc::new(move |path: &str| {
            let file = path.strip_prefix(&format!("/data/{BUILD}/web/"))?;
            let source = match file == crate::release::HASHES {
                true => hashes.clone(),
                false => release.join(file),
            };
            std::fs::read(source).ok()
        });
        let serving = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (acceptor, file, heard) =
                    (acceptor.clone(), Arc::clone(&file), Arc::clone(&heard));
                tokio::spawn(async move {
                    let mut stream = BufReader::new(acceptor.accept(stream).await?);
                    let mut head = Vec::new();
                    while !head.ends_with(b"\r\n\r\n") {
                        if stream.read_until(b'\n', &mut head).await? == 0 {
                            return Ok(());
                        }
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
                    let (status, body) = match file(&path) {
                        Some(body) => ("200 OK", body),
                        None => ("404 Not Found", Vec::new()),
                    };
                    heard.lock().unwrap().push(path);
                    let length = body.len();
                    let answer = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                    );
                    stream.write_all(answer.as_bytes()).await?;
                    stream.write_all(&body).await?;
                    stream.shutdown().await
                });
            }
        });
        Self {
            url,
            certificate,
            asked,
            serving,
        }
    }

    fn take_asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

/// A server for 127.0.0.1 with a key known to all and a certificate made here, and the certificate as PEM.
fn tls() -> (rustls::ServerConfig, String) {
    let key = SigningKey::from_bytes(&[7; 32]);
    let name = x509_cert::name::Name::from_str("CN=127.0.0.1").unwrap();
    let mut certificate = CertificateBuilder::new(
        Profile::Leaf {
            issuer: name.clone(),
            enable_key_agreement: false,
            enable_key_encipherment: false,
        },
        x509_cert::serial_number::SerialNumber::from(1_u32),
        x509_cert::time::Validity::from_now(std::time::Duration::from_secs(24 * 60 * 60)).unwrap(),
        name,
        x509_cert::spki::SubjectPublicKeyInfoOwned::from_key(key.verifying_key()).unwrap(),
        &key,
    )
    .unwrap();
    let address = OctetString::new([127, 0, 0, 1]).unwrap();
    certificate
        .add_extension(&SubjectAltName(vec![GeneralName::IpAddress(address)]))
        .unwrap();
    let signature = key.sign(&certificate.finalize().unwrap()).to_bytes();
    let certificate = certificate
        .assemble(BitString::from_bytes(&signature).unwrap())
        .unwrap();
    let private = key.to_pkcs8_der().unwrap().as_bytes().to_vec();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.to_der().unwrap().into()],
            rustls::pki_types::PrivatePkcs8KeyDer::from(private).into(),
        )
        .unwrap();
    (config, certificate.to_pem(LineEnding::LF).unwrap())
}

/// `be` as a deploy ships it: alone but for the `build-info.json` beside it, which names the
/// release `mirror` serves, whose hashes `hashes` lists.
fn deployed(directory: &Path, mirror: &Mirror, hashes: &Path) -> PathBuf {
    let listed = std::fs::read(hashes).expect("the release's hashes are readable");
    let metadata = Metadata {
        apps: Some(ReleaseApps {
            url: format!("{}/data/{BUILD}/web", mirror.url),
            sha256: be_lib_sha256::sha256(&listed),
        }),
        ..Metadata::parse(&format!("{{\"id\": \"{BUILD}\"}}")).unwrap()
    };
    std::fs::create_dir_all(directory).unwrap();
    std::fs::write(directory.join(be_lib_build_id::FILE), metadata.for_be()).unwrap();
    std::fs::write(directory.join("mirror.pem"), &mirror.certificate).unwrap();
    let be = directory.join("be");
    std::fs::copy(std::env::var_os("BE").expect("BE names `be`"), &be).unwrap();
    be
}

/// A deployed `be` ships with no app, so what it knows of a block's type it reads from its
/// release: a text is written through the type module the mirror serves, and read again by the
/// next `be`, which has every file it needs in its cache.
#[tokio::test]
async fn a_deployed_be_reads_a_block_through_its_releases_type_module() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let page = Uuid::now_v7();
    let workspace = owner.find("Tracker", |_| true).await.unwrap().id;
    owner
        .peer()
        .create_block(
            page,
            be_type_text::TextContent::CONTENT_TYPE,
            BlockParent::Block(workspace),
            &BlockMetadata::named("Notes"),
            false,
        )
        .await
        .unwrap();
    let (settings, account, identity) = agent(&harness, &owner, None).await;
    let edit = be_block_graph::Access::Edit;
    owner
        .peer()
        .share(page, account, edit, &identity)
        .await
        .unwrap();

    let named = |name| PathBuf::from(std::env::var_os(name).expect(name));
    let mirror = Mirror::serve(named("RELEASE"), named("RELEASE_HASHES")).await;
    let directory = harness.directory.join("deployed");
    let be = deployed(&directory, &mirror, &named("RELEASE_HASHES"));
    let run = async |arguments: &[&str]| {
        let mut command = Command::new(&be);
        command.env_clear().args(arguments);
        command.env("BE3_CACHE", directory.join("cache"));
        command.env("SSL_CERT_FILE", directory.join("mirror.pem"));
        let credentials = serde_json::json!({
            "server": settings.server,
            "organization": settings.organization,
            "token": settings.token,
            "recovery_phrase": settings.phrase,
        });
        command.env("BE3_AGENT_CREDENTIALS", credentials.to_string());
        let output = tokio::task::spawn_blocking(move || command.output());
        let output = output.await.unwrap().expect("be runs");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "be {arguments:?}: {said}");
        String::from_utf8(output.stdout).unwrap()
    };

    run(&["whoami"]).await;
    assert_eq!(
        mirror.take_asked(),
        Vec::<String>::new(),
        "nothing it needs no type for"
    );

    let page = page.to_string();
    run(&[&page, "write", "Read from the release."]).await;
    let asked = mirror.take_asked();
    for file in [crate::release::HASHES, "apps.json", "text_block_types.wasm"] {
        let path = format!("/data/{BUILD}/web/{file}");
        assert_eq!(
            asked.iter().filter(|asked| **asked == path).count(),
            1,
            "{file} is downloaded once: {asked:?}"
        );
    }

    let read = run(&[&page, "cat"]).await;
    assert_eq!(read.trim(), "Read from the release.");
    assert_eq!(
        mirror.take_asked(),
        Vec::<String>::new(),
        "it reads its cache"
    );
    harness.stop().await;
}
