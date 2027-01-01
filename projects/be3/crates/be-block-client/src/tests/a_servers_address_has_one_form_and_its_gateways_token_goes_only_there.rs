use crate::{authorize, gateway_header, server_address, socket_url};

#[test]
fn a_servers_address_has_one_form_and_its_gateways_token_goes_only_there() {
    for (written, address) in [
        (
            " HTTPS://Blocks.Example.com:443/ ",
            "https://blocks.example.com",
        ),
        ("wss://blocks.example.com", "https://blocks.example.com"),
        ("http://blocks.example.com:80", "http://blocks.example.com"),
        (
            "http://blocks.example.com:443",
            "http://blocks.example.com:443",
        ),
        ("http://[::1]:8080/Path/", "http://[::1]:8080/Path"),
        ("Blocks.example.com/", "https://blocks.example.com"),
        ("", ""),
    ] {
        assert_eq!(server_address(written), address, "{written}");
        assert_eq!(server_address(address), address);
    }

    authorize([("https://one-form.example.com", "the-token")]);
    let sent = |url: &str| gateway_header(&socket_url(url)).is_some();
    assert!(sent("https://one-form.example.com"));
    assert!(!sent("http://one-form.example.com"), "in the clear");
    assert!(!sent("https://one-form.example.com:8443"));
}
