use super::*;

#[test]
fn an_argument_opens_a_link_or_a_file_that_is_there_and_an_option_neither() {
    let link = |address: &str| Some(OpenedWith::Link(address.to_owned()));
    assert_eq!(
        named("https://example.com/#a"),
        link("https://example.com/#a")
    );
    assert_eq!(named("be3:open"), link("be3:open"));
    for neither in [
        "--desktop",
        "--page=https://example.com/",
        "C:\\none",
        "none",
        "a b:c",
        "",
    ] {
        assert_eq!(named(neither), None, "{neither:?}");
    }
    let here = std::env::current_dir().expect("a directory");
    let Some(OpenedWith::File(file)) = named(".") else {
        panic!("a folder that is there opens");
    };
    let FileSource::Path(path) = file.source else {
        panic!("it opens by its path");
    };
    assert!(path.is_absolute());
    assert_eq!(path.canonicalize().ok(), here.canonicalize().ok());
}
