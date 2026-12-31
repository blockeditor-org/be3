use super::*;

/// A link that waits though its server was not reached says why, and is tried again, on the page
/// it is opened on and beside the ways in.
#[test]
fn a_link_whose_server_is_not_reached_is_tried_again() {
    let why = || create_memo(|| Some("The server can’t be reached.".to_owned()));
    paintings_of("a_link_is_tried_again", move || {
        view! {
            <LinkPage
                reading={create_memo(|| false)}
                error={none()}
                unread={why()}
                back={|| {}}
                on_open={|_: String| {}}
                on_again={|| {}}
            />
        }
    });
    paintings_of("a_link_is_tried_again_beside_the_ways_in", move || {
        let waits =
            create_memo(|| Some("Sign in or create an account to open the link.".to_owned()));
        view! {
            <Welcome ways={ways(waits, why())} />
        }
    });
}
