use be_type_map::{MapColor, MapCoordinate, MapPoint};

use super::*;

#[test]
fn the_inspector_shows_the_region_and_the_point_selected() {
    let point = MapPoint {
        id: Uuid::from_u128(1),
        block_id: Uuid::from_u128(2),
        position: MapCoordinate {
            latitude: 12.0,
            longitude: 30.0,
        },
        color: MapColor::Default,
    };
    let mut content = MapContent::default();
    content.apply(&Map::add(&point));
    let mut editor = holding(BeuiTest::editing(Uuid::new_v4()), content);
    editor.click(format!("map.point.{}", point.id));
    editor.settle();
    editor.snapshot("the_inspector_of_a_point");
    editor.snapshot_light_and_on_e_paper("the_inspector_of_a_point");

    editor.click("map.point.back");
    editor.settle();
    assert!(editor.shown(&format!("map.point.{}", point.id)));
}
