use super::*;

fn slab(right: f32) -> EffectSlab {
    EffectSlab {
        effect: "glass".to_owned(),
        panes: vec![EffectPane {
            rect: Rect::from_min_max(Pos2::new(1.0, 2.0), Pos2::new(right, 12.0)),
            radii: [4.0; 4],
            fill: [1, 2, 3, 4],
            params: vec![5, 6],
        }],
    }
}

#[test]
fn a_frame_says_which_host_state_it_was_laid_out_against() {
    let laid = frame(41);
    round_trips(&laid);
    let presented = PresentCommit {
        serial: laid.serial,
        repaint_after_micros: Some(16_000),
        animating: true,
        input_waiting: false,
        presented: Some(PresentedFrame {
            sequence: 3,
            painted: vec![ScreenPlacement {
                screen: ScreenId(2),
                instance: EditorInstanceId(1),
                view: ViewId::MAIN,
                surface: 4,
                width: 30,
                height: 40,
                scale_factor: 2.0,
                raster: 2.0,
            }],
            loading: vec![ScreenId(2)],
            failed: vec![ScreenId(1)],
            empty: vec![ScreenId(2)],
            effects: vec![ScreenEffects {
                screen: ScreenId(2),
                slabs: vec![slab(20.0)],
            }],
        }),
    };
    round_trips(&presented);
    assert_eq!(presented.validate(), Ok(()));
    let mut nowhere = presented;
    let frame = nowhere.presented.as_mut().expect("it presents");
    frame.effects[0].slabs = vec![slab(f32::NAN)];
    assert!(nowhere.validate().is_err(), "a pane is somewhere");
}
