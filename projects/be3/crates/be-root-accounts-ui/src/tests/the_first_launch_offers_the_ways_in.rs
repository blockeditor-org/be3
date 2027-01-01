use super::*;

/// A device with no account shows what it is for and the ways in: beside each other in a wide
/// window, and with the ways in at the bottom of a phone.
#[test]
fn the_first_launch_offers_the_ways_in() {
    paintings_of("the_first_launch_offers_the_ways_in", || {
        view! {
            <Welcome ways={ways(none(), none())} />
        }
    });
}
