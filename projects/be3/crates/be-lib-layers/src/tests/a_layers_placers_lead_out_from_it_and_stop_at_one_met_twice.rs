use super::*;

#[test]
fn a_layers_placers_lead_out_from_it_and_stop_at_one_met_twice() {
    let placed = |id: u64, placer: Option<u64>| {
        let mut placed = layer(id, pos2(0.0, 0.0), (10, 10));
        placed.input.placer = placer.map(LayerId);
        placed
    };
    let layers = window(vec![
        placed(1, None),
        placed(2, Some(1)),
        placed(3, Some(2)),
        placed(4, Some(6)),
        placed(5, Some(4)),
        placed(6, Some(5)),
    ]);
    let ids = |id| {
        layers
            .placers(LayerId(id))
            .map(|layer| layer.id.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(3), vec![3, 2, 1], "innermost first, out to the root");
    assert_eq!(ids(5), vec![5, 4, 6], "a cycle ends where it comes round");
    assert!(ids(9).is_empty(), "no layer, no placers");
    assert_eq!(layers.topmost(pos2(5.0, 5.0)), Some(LayerId(6)));
}
