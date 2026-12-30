use be_lib_glass_look::NAME;

use super::*;
use crate::WindowId;
use crate::reactive::*;
use crate::styled::{Card, Dialog, Select};

/// Glass over glass would cut away what is written on the first, whatever lies between them.
#[test]
fn what_opens_from_a_panel_of_glass_is_a_solid_panel() {
    // In a window and as a sheet over a sheet.
    for size in [vec2(1000.0, 700.0), vec2(390.0, 700.0)] {
        for carded in [false, true] {
            let _root = RootScope::new();
            let select = NodeRef::new();
            let document = build_node(move || {
                let field = move || {
                    let options = view! {
                        <unstyled::ChoiceItem value="String" label="String" />
                        <unstyled::ChoiceItem value="Number" label="Number" />
                    };
                    view! {
                        <Select @node_ref=&select options selected=Some("String") />
                    }
                };
                view! {
                    <Dialog open=true title="A form" on_dismiss={|| ()}>
                        {match carded {
                            true => view! {
                                <Card>{field()}</Card>
                            },
                            false => field(),
                        }}
                    </Dialog>
                }
            });
            let mut harness = Harness::sized(document, size);
            harness.settle();
            harness
                .context()
                .windows()
                .set_hosted_effect(WindowId::MAIN, Some(NAME));
            harness.settle();
            let panes = |harness: &Harness| panes_in(harness.document(), WindowId::MAIN);
            assert_eq!(panes(&harness).len(), 1, "{:?}", panes(&harness));
            let punches = |harness: &mut Harness| {
                let shapes = harness.frame(Vec::new()).main().shapes();
                (shapes.iter())
                    .filter(|shape| matches!(shape, Shape::Punch { .. }))
                    .count()
            };
            let cut = punches(&mut harness);
            harness.click(harness.center(select.get()));
            harness.settle();
            harness.find("select.list");
            assert_eq!(panes(&harness).len(), 1, "{:?}", panes(&harness));
            assert_eq!(punches(&mut harness), cut, "and it cuts nothing away");
        }
    }
}
