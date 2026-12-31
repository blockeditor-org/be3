use super::*;

/// A device with no account shows what it is for and the ways in: beside each other in a wide
/// window, and with the ways in at the bottom of a phone.
#[test]
fn the_first_launch_offers_the_ways_in() {
    paintings_of("the_first_launch_offers_the_ways_in", || {
        view! {
            <Welcome
                kept_in_browser={create_memo(|| false)}
                waits={none()}
                error={none()}
                on_device={|| {}}
                on_sign_in={|| {}}
                on_link={|| {}}
            />
        }
    });
}
