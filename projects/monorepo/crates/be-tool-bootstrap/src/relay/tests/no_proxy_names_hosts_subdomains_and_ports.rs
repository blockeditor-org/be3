use super::*;

#[test]
fn no_proxy_names_hosts_subdomains_and_ports() {
    let used = |no_proxy: &str| {
        proxy_for(SERVER, "http://proxy", no_proxy)
            .unwrap()
            .is_some()
    };
    for excluding in [
        "*",
        "nl.example.com",
        "NL.Example.com",
        "nl.example.com:443",
        "localhost, example.com",
        "example.com:443",
        ".example.com",
        "*.example.com",
        ".example.com:443",
    ] {
        assert!(!used(excluding), "{excluding}");
    }
    for other in [
        "",
        ",",
        ".",
        "nl.example.com:8443",
        "example.com:80",
        ".nl.example.com",
        "le.com",
        "other.com",
        "192.168.0.0/16",
        "::1",
    ] {
        assert!(used(other), "{other}");
    }
}
