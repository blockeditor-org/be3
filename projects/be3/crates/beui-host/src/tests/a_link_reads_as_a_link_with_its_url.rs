use accesskit::Role;

use super::*;
use crate::reactive::*;
use crate::styled::*;

/// A `Link` is a `Link` node with its name and URL, which Enter follows and Space does not; a
/// disabled one reads as disabled.
#[test]
fn a_link_reads_as_a_link_with_its_url() {
    let _root = crate::reactive::RootScope::new();
    let followed = create_signal(0);
    let (document, [_link, _unavailable]) = toolbar_of(move || {
        [
            view! {
                <Link
                    label="Read the guide"
                    href={Some("https://example.com/guide".to_owned())}
                    on_click={move || followed.update(|followed| *followed += 1)}
                />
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

    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Space, Modifiers::NONE);
    assert_eq!(followed.get_untracked(), 0, "Space does not follow a link");
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(followed.get_untracked(), 1, "Enter follows it");
}
