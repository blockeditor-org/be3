use super::*;
use crate::reactive::view;

#[test]
fn a_disabled_link_has_no_href_on_the_html_core() {
    let markup = crate::html::render_to_string(|| {
        view! {
            <Root>
                <List spacing=Space::Md>
                    <Link label="Followed" href={Some("/followed".to_owned())} />
                    <Link
                        label="Unavailable"
                        href={Some("/unavailable".to_owned())}
                        disabled=true
                    />
                </List>
            </Root>
        }
    });
    assert!(
        markup.contains("<a href=\"/followed\""),
        "an enabled link is an <a> with its URL: {markup}"
    );
    assert!(
        !markup.contains("/unavailable"),
        "a disabled link has no href: {markup}"
    );
    assert!(
        markup.contains("role=\"link\" aria-label=\"Unavailable\""),
        "a disabled link, an <a> with no href, still reads as a link: {markup}"
    );
}
