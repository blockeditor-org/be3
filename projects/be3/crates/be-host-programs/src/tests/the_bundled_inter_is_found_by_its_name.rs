use resvg::usvg::fontdb::{Family, Query};

use super::*;

#[test]
fn the_bundled_inter_is_found_by_its_name() {
    let fonts = icons::bundled_fonts();
    for name in ["Inter", "Inter Variable", "Hack"] {
        let query = Query {
            families: &[Family::Name(name)],
            ..Query::default()
        };
        assert!(fonts.query(&query).is_some(), "{name} is found");
    }
}
