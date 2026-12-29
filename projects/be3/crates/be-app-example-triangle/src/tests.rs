use be_sdk::be_block_content::BlockContent;
use be_sdk::testing::{GraphCommand, Host, open};
use be_sdk::{
    App, Creation, EditorInstanceId, FrameSpec, Module, Opening, Rect, ShownView, View, pos2, vec2,
};
use be_type_example_triangle::TriangleContent;

use crate::root::Triangle;

mod a_triangle_asks_to_be_painted_until_it_has_been;
mod creating_a_triangle_makes_a_block_with_no_state;

fn region() -> ShownView {
    let host = Host::default();
    host.set_instance(EditorInstanceId(1));
    // The view names it for as long as the test runs.
    let editor = **Box::leak(Box::new(open(&host, uuid::Uuid::nil())));
    ShownView {
        editor,
        view: View::MAIN,
        block: None,
        rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)),
        visible: vec2(0.0, 0.0),
        scale_factor: 1.0,
        raster: 1.0,
        pixels: [400, 300],
        spec: FrameSpec::default(),
        describe: None,
        hidden: false,
        windows: false,
        fit: false,
        docked: false,
        covered: false,
        host_place: None,
        origin: None,
        anchor_space: None,
        insets: Default::default(),
        effects: Default::default(),
    }
}
