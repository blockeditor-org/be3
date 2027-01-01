use std::path::PathBuf;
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

fn named(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).expect(name))
}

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
/// release its mirror serves.
pub(super) struct Deployed {
    directory: PathBuf,
    mirror: Mirror,
    credentials: serde_json::Value,
}

impl Deployed {
    /// Deploys one of `harness`, signed in with `settings`.
    pub async fn start(harness: &Harness, settings: &Settings) -> Self {
        let hashes = named("RELEASE_HASHES");
        let listed = std::fs::read(&hashes).expect("the release's hashes are readable");
        let mirror = Mirror::serve(named("RELEASE"), hashes).await;
        let metadata = Metadata {
            apps: Some(ReleaseApps {
                url: format!("{}/data/{BUILD}/web", mirror.url),
                sha256: be_lib_sha256::sha256(&listed),
            }),
            ..Metadata::parse(&format!("{{\"id\": \"{BUILD}\"}}")).unwrap()
        };
        let directory = harness.directory.join("deployed");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(be_lib_build_id::FILE), metadata.for_be()).unwrap();
        std::fs::write(directory.join("mirror.pem"), &mirror.certificate).unwrap();
        // Another process copies it: were it written here, a process another test starts
        // meanwhile would hold it open for writing, and it could not be run ("Text file busy").
        let copied = Command::new("cp")
            .arg(named("BE"))
            .arg(directory.join("be"))
            .status();
        assert!(copied.unwrap().success(), "be is copied");
        Self {
            directory,
            mirror,
            credentials: serde_json::json!({
                "server": settings.server,
                "organization": settings.organization,
                "token": settings.token,
                "authentication": settings.token.is_empty().then_some("proxy"),
                "recovery_phrase": settings.phrase,
            }),
        }
    }

    /// `be ARGUMENTS`, as a process of its own.
    pub fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(self.directory.join("be"));
        command.env_clear().args(arguments);
        command.env("BE3_CACHE", self.directory.join("cache"));
        command.env("SSL_CERT_FILE", self.directory.join("mirror.pem"));
        command.env("BE3_AGENT_CREDENTIALS", self.credentials.to_string());
        command
    }

    /// Runs `be ARGUMENTS` to its end, with `typed` on its standard input.
    pub async fn run(&self, arguments: &[&str], typed: &str) -> Ran {
        let be = self.talk(arguments);
        be.ends(typed).await
    }

    /// Starts `be ARGUMENTS`, to be typed to.
    pub fn talk(&self, arguments: &[&str]) -> Talking {
        let mut command = self.command(arguments);
        let piped = std::process::Stdio::piped;
        command.stdin(piped()).stdout(piped()).stderr(piped());
        let mut child = command.spawn().expect("be runs");
        let said = std::io::BufReader::new(child.stdout.take().unwrap());
        Talking {
            child: Some(child),
            said: Some(said),
        }
    }

    /// The files of its release it downloaded since this was last asked, in order.
    pub fn take_downloaded(&self) -> Vec<String> {
        let release = format!("/data/{BUILD}/web/");
        std::mem::take(&mut *self.mirror.asked.lock().unwrap())
            .into_iter()
            .map(|path| path.strip_prefix(&release).unwrap_or(&path).to_owned())
            .collect()
    }
}

/// How a `be` that ran ended.
#[derive(Debug)]
pub(super) struct Ran {
    pub code: Option<i32>,
    pub said: String,
    pub complained: String,
}

impl Ran {
    /// What it printed, which did not fail.
    pub fn printed(self) -> String {
        assert_eq!(self.code, Some(0), "{self:?}");
        self.said
    }
}

/// A `be` running, which goes with the test should it fail.
pub(super) struct Talking {
    child: Option<std::process::Child>,
    said: Option<std::io::BufReader<std::process::ChildStdout>>,
}

impl Drop for Talking {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Talking {
    /// The next line it prints, once it does.
    pub async fn says(&mut self) -> String {
        let mut said = self.said.take().unwrap();
        let (line, said) = tokio::task::spawn_blocking(move || {
            let mut line = String::new();
            std::io::BufRead::read_line(&mut said, &mut line).unwrap();
            (line, said)
        })
        .await
        .unwrap();
        self.said = Some(said);
        line.trim_end().to_owned()
    }

    pub fn id(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// Waits for it to end with its standard input left open.
    pub async fn stops(mut self) -> Ran {
        let input = self.child.as_mut().unwrap().stdin.take();
        let ran = tokio::task::spawn_blocking(move || self.ended()).await;
        drop(input);
        ran.unwrap()
    }

    /// Types `typed` and no more, and answers how it ended, with what it said since.
    pub async fn ends(self, typed: &str) -> Ran {
        let typed = typed.to_owned();
        tokio::task::spawn_blocking(move || {
            let mut input = self.child.as_ref().unwrap().stdin.as_ref().unwrap();
            // One that reads none may have ended already.
            let _ = std::io::Write::write_all(&mut input, typed.as_bytes());
            self.ended()
        })
        .await
        .unwrap()
    }

    /// Waits for it to end, with nothing more typed.
    fn ended(mut self) -> Ran {
        let mut said = String::new();
        let mut printed = self.said.take().unwrap();
        let child = self.child.as_mut().unwrap();
        drop(child.stdin.take());
        std::io::Read::read_to_string(&mut printed, &mut said).unwrap();
        let output = self.child.take().unwrap().wait_with_output().unwrap();
        Ran {
            code: output.status.code(),
            said,
            complained: String::from_utf8(output.stderr).unwrap(),
        }
    }
}
