use std::io::Write;

pub(crate) trait Http: Send + Sync {
    /// Asks for `url` and writes what it answers into `into`, whatever the status returned.
    fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        into: &mut dyn Write,
    ) -> Result<u16, String>;
}

pub(crate) fn get(
    http: &dyn Http,
    url: &str,
    headers: &[(&str, &str)],
) -> Result<(u16, Vec<u8>), String> {
    let mut body = Vec::new();
    let status = http.send("GET", url, headers, &mut body)?;
    Ok((status, body))
}

#[cfg(target_os = "android")]
pub(crate) struct Network(ureq::Agent);

#[cfg(target_os = "android")]
impl Network {
    pub(crate) fn new() -> Self {
        use std::time::Duration;

        let agent = ureq::AgentBuilder::new()
            .https_only(false)
            .timeout_connect(Duration::from_secs(30))
            .timeout_read(Duration::from_secs(60))
            .user_agent("be-launcher")
            .build();
        Self(agent)
    }
}

#[cfg(target_os = "android")]
impl Http for Network {
    fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        into: &mut dyn Write,
    ) -> Result<u16, String> {
        let mut request = self.0.request(method, url);
        for (name, value) in headers {
            request = request.set(name, value);
        }
        let response = match request.call() {
            Ok(response) | Err(ureq::Error::Status(_, response)) => response,
            Err(error) => return Err(format!("{error}.")),
        };
        let status = response.status();
        std::io::copy(&mut response.into_reader(), into)
            .map_err(|error| format!("{url}: {error}."))?;
        Ok(status)
    }
}

/// What a launcher on this machine asks with, which is there to be driven: curl knows the proxies
/// and the certificates of the machine.
#[cfg(not(target_os = "android"))]
pub(crate) struct Network;

#[cfg(not(target_os = "android"))]
impl Http for Network {
    fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        into: &mut dyn Write,
    ) -> Result<u16, String> {
        let mut curl = std::process::Command::new("curl");
        curl.args(["--silent", "--show-error", "--location", "--request"])
            .args([method, "--user-agent", "be-launcher", "--proto", "=https"])
            .args(["--write-out", "%{stderr}%{http_code}"]);
        for (name, value) in headers {
            curl.args(["--header", &format!("{name}: {value}")]);
        }
        let mut curl = curl
            .args(["--", url])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| format!("could not run curl: {error}"))?;
        let mut body = curl.stdout.take().expect("it is piped");
        if let Err(error) = std::io::copy(&mut body, into) {
            let _ = curl.kill();
            let _ = curl.wait();
            return Err(format!("{url}: {error}."));
        }
        let output = curl.wait_with_output().map_err(|error| error.to_string())?;
        let said = String::from_utf8_lossy(&output.stderr);
        match said.trim().parse() {
            Ok(status) if output.status.success() => Ok(status),
            _ => Err(format!("{url}: {}", said.trim())),
        }
    }
}
