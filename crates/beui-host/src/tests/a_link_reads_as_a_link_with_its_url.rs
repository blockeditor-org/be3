use accesskit::Role;

use super::*;
use crate::reactive::*;
use crate::styled::*;

/// A `Link` is a `Link` node with its name and URL; a disabled one reads as disabled.
#[test]
fn a_link_reads_as_a_link_with_its_url() {
    let _root = crate::reactive::RootScope::new();
    let (document, [_link, _unavailable]) = toolbar_of(|| {
        [
            view! {
                <Link label="Read the guide" href={Some("https://example.com/guide".to_owned())} />
            },
            view! {
                <Link label="Unavailable" disabled=true />
            },
        ]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let links: Vec<_> = harness
        .accessible()
        .into_iter()
        .filter(|node| node.role() == Role::Link)
        .collect();
    let guide = links
        .iter()
        .find(|node| node.label() == Some("Read the guide"))
        .expect("the link is in the accessibility tree");
    assert_eq!(guide.url(), Some("https://example.com/guide"));
    assert!(!guide.is_disabled());
    let unavailable = links
        .iter()
        .find(|node| node.label() == Some("Unavailable"))
        .expect("the disabled link is in the accessibility tree");
    assert!(unavailable.is_disabled());
}
