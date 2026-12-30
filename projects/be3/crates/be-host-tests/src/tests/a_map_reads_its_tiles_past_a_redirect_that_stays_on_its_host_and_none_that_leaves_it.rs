use std::sync::{Arc, Mutex, PoisonError};

use be_sim_host::Answer;

use super::*;

const TILES: &str = "tiles.openfreemap.org";

/// The map asks `tiles.openfreemap.org`, the one host its manifest lists, for where its tiles
/// are, which redirects it. What the redirect leads to there it reads, and asks for a tile it
/// names; one that leads to another host is refused, and that host hears nothing.
#[test]
fn a_map_reads_its_tiles_past_a_redirect_that_stays_on_its_host_and_none_that_leaves_it() {
    let asked = |to: &'static str, shows: &str| {
        let mut host = HostTest::start(Options::default());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hears = Arc::clone(&heard);
        host.serve_web(move |url| {
            hears
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.to_owned());
            match url.strip_prefix(TILES) {
                Some("/planet") => Answer::Redirect(to.to_owned()),
                Some("/current") => Answer::Body(
                    format!(r#"{{"tiles":["https://{TILES}/{{z}}/{{x}}/{{y}}.pbf"]}}"#)
                        .into_bytes(),
                ),
                _ => Answer::NotFound,
            }
        });
        add_to_my_files(&mut host, "Map");
        host.click("#map.error");
        host.wait(shows);
        host.close();
        heard.lock().unwrap_or_else(PoisonError::into_inner).clone()
    };

    // The tiles named are asked for: the test's host has none.
    let heard = asked("/current", "404");
    assert!(heard.contains(&format!("{TILES}/current")), "{heard:?}");
    assert!(heard.iter().any(|url| url.ends_with(".pbf")), "{heard:?}");

    let heard = asked("https://elsewhere.test/current", "tile source could not");
    assert!(
        heard.iter().all(|url| url.starts_with(TILES)),
        "nothing is sent to the host it leads to: {heard:?}"
    );
}
