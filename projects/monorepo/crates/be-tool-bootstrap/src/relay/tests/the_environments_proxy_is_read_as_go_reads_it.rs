use super::*;

#[test]
fn the_environments_proxy_is_read_as_go_reads_it() {
    let read = |https_proxy: &str| {
        proxy_for(SERVER, https_proxy, "").map(|proxy| {
            proxy.map(|proxy| (proxy.address, proxy.authorization, proxy.tls.is_some()))
        })
    };
    let proxy = |address: &str, authorization: Option<&str>, tls| {
        let authorization = authorization.map(str::to_owned);
        Ok(Some((address.to_owned(), authorization, tls)))
    };
    assert_eq!(read(""), Ok(None));
    assert_eq!(read("http://proxy:3128/"), proxy("proxy:3128", None, false));
    assert_eq!(read("http://proxy"), proxy("proxy:80", None, false));
    assert_eq!(read("proxy:3128"), proxy("proxy:3128", None, false));
    assert_eq!(read("HTTPS://proxy"), proxy("proxy:443", None, true));
    assert_eq!(read("http://[::1]"), proxy("[::1]:80", None, false));
    assert_eq!(read("http://[::1]:8"), proxy("[::1]:8", None, false));
    // "user:p@ss", the @ escaped, and a password with characters that should have been.
    let authorization = Some("Basic dXNlcjpwQHNz");
    assert_eq!(
        read("user:p%40ss@proxy:1"),
        proxy("proxy:1", authorization, false)
    );
    assert_eq!(
        read("http://user:p@ss@proxy:1"),
        proxy("proxy:1", authorization, false)
    );
    let authorization = Some("Basic dXNlcjpwL3c=");
    assert_eq!(
        read("http://user:p/w@proxy:1"),
        proxy("proxy:1", authorization, false)
    );
    for refused in [
        "socks5://user:secret@proxy:1",
        "user:secret://@",
        "http://user:secret@",
    ] {
        let error = read(refused).unwrap_err();
        assert!(
            !error.contains("secret") && !error.contains("user"),
            "{error}"
        );
    }
}
