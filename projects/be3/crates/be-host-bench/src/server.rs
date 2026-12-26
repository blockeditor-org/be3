use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use be_server::store::ServerStore;

use crate::cores::Cores;

pub const EMAIL: &str = "ada@example.com";
pub const SERVE: &str = "serve";

pub struct Server {
    pub address: SocketAddr,
    pub url: String,
    /// The account `serve` made.
    pub account: uuid::Uuid,
    /// The browser session `serve` made for the account, which approves sign-ins.
    cookie: String,
    child: Option<Child>,
}

impl Server {
    pub fn start(build_info: &Path, data: &Path, cores: &Cores) -> Result<Self, String> {
        let me = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut command = Command::new(me);
        command
            .arg(SERVE)
            .arg(build_info)
            .arg(data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        cores.keep_to_server(&mut command);
        let mut child = command
            .spawn()
            .map_err(|error| format!("could not start the server: {error}"))?;
        let mut stdout = BufReader::new(child.stdout.take().ok_or("the server has no output")?);
        let mut line = String::new();
        let _ = stdout.read_line(&mut line);
        std::thread::spawn(move || std::io::copy(&mut stdout, &mut std::io::stderr()));
        let mut said = line.split_whitespace();
        let mut next = || said.next().unwrap_or_default();
        let (address, account, cookie) = (next(), next(), next());
        let (Ok(address), Ok(account)) = (address.parse::<SocketAddr>(), account.parse()) else {
            drop(child.stdin.take());
            let status = child.wait().map_err(|error| error.to_string())?;
            return Err(format!(
                "the server ({status}) did not say where it listens: {line:?}"
            ));
        };
        Ok(Self {
            address,
            url: format!("http://{address}"),
            account,
            cookie: cookie.to_owned(),
            child: Some(child),
        })
    }

    /// Takes the server away from the devices, or gives it back where it was.
    pub fn reachable(&mut self, reachable: bool) -> Result<(), String> {
        let word = match reachable {
            true => "up",
            false => "down",
        };
        let server = self.child.as_mut().and_then(|child| child.stdin.as_mut());
        writeln!(server.ok_or("the server has no input")?, "{word}")
            .map_err(|error| format!("could not take the server {word}: {error}"))
    }

    pub fn approve(&self, code: &str) -> Result<(), String> {
        let mut browser = Browser {
            address: self.address,
            cookie: self.cookie.clone(),
        };
        browser.submit(
            &format!("/auth?code={code}"),
            "/auth/approve",
            &[("code", code)],
        )?;
        Ok(())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

pub fn serve(build_info: &Path, data: &Path) -> Result<(), String> {
    be_lib_build_id::install_from(build_info)?;
    let (say, mut said) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let _ = say.send(line);
        }
    });
    let mut address = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut told = false;
    loop {
        // Its connections run in it, and go with it as the server is taken away.
        let runtime = tokio::runtime::Runtime::new().map_err(|error| error.to_string())?;
        let mut down = None;
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind(address)
                .await
                .map_err(|error| format!("could not listen on {address}: {error}"))?;
            address = listener.local_addr().map_err(|error| error.to_string())?;
            if !std::mem::replace(&mut told, true) {
                let (account, cookie) = make_account(data)
                    .await
                    .map_err(|error| format!("could not make the account: {error}"))?;
                let mut stdout = std::io::stdout();
                writeln!(stdout, "{address} {account} {cookie}")
                    .and_then(|()| stdout.flush())
                    .map_err(|error| error.to_string())?;
            }
            be_server::serve_with_config(
                listener,
                data.to_path_buf(),
                be_server::ServerConfig::OPEN,
                async { down = said.recv().await },
            )
            .await
            .map_err(|error| format!("the server stopped: {error}"))
        })?;
        drop(runtime);
        if down.is_none() || said.blocking_recv().is_none() {
            return Ok(());
        }
    }
}

async fn make_account(data: &Path) -> Result<(uuid::Uuid, String), be_server::ServerError> {
    let store = ServerStore::open(data)?;
    let (profile, _) = store.register(EMAIL, "Ada").await?;
    let cookie = store.browser_session(profile.account).await?;
    Ok((profile.account, cookie))
}

struct Browser {
    address: SocketAddr,
    cookie: String,
}

impl Browser {
    fn request(&mut self, method: &str, path: &str, body: &str) -> Result<(u16, String), String> {
        let address = self.address;
        let mut stream = TcpStream::connect(address).map_err(|error| error.to_string())?;
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nCookie: be3-account={}\r\nContent-Length: {}\r\nContent-Type: application/x-www-form-urlencoded\r\nConnection: close\r\n\r\n{body}",
            self.cookie,
            body.len()
        )
        .map_err(|error| error.to_string())?;
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .map_err(|error| error.to_string())?;
        if let Some(cookie) = response.split("Set-Cookie: be3-account=").nth(1) {
            self.cookie = cookie.split(';').next().unwrap_or_default().to_owned();
        }
        let status = response
            .split_whitespace()
            .nth(1)
            .and_then(|status| status.parse().ok())
            .ok_or_else(|| format!("the portal answered {method} {path} with {response:?}"))?;
        Ok((status, response))
    }

    fn submit(&mut self, page: &str, action: &str, fields: &[(&str, &str)]) -> Result<(), String> {
        let (_, form) = self.request("GET", page, "")?;
        let csrf = form
            .split("\"csrf\":\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .ok_or_else(|| format!("{page} has no form: {form}"))?;
        let body = std::iter::once(("csrf", csrf))
            .chain(fields.iter().copied())
            .map(|(key, value)| format!("{}={}", encode(key), encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        match self.request("POST", action, &body)? {
            (303, _) => Ok(()),
            (status, page) => Err(format!(
                "the portal answered {action} with {status}: {page}"
            )),
        }
    }
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            byte => format!("%{byte:02X}"),
        })
        .collect()
}
