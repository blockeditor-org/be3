use super::*;

/// Whatever a page's address says, what it opens is on the page's own server, or nothing.
#[test]
fn a_link_to_a_page_does_not_choose_the_dev_workspaces_server() {
    let own = "https://be3.example";
    let server = |argument: &str, origin| {
        dev_workspace_server(&[argument.to_owned()], origin).expect("it is read")
    };
    assert_eq!(
        server("--dev-workspace", Some(own)),
        Some(Some(own.to_owned()))
    );
    // `?dev-workspace=https://other.example`, and with its `=` encoded.
    let other = "--dev-workspace=https://other.example";
    assert_eq!(server(other, Some(own)), None);
    assert_eq!(server("--dev-workspace=", Some(own)), None);
    // Natively it is the person's own command line.
    assert_eq!(
        server(other, None),
        Some(Some("https://other.example".to_owned()))
    );
    assert_eq!(server("--dev-workspace", None), Some(None));
}
