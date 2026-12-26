use super::*;
use crate::primitives::Text;
use crate::styled::*;

#[test]
fn every_styled_interactive_control_paints_a_keyboard_focus_ring() {
    let controls: &[fn() -> NodeId] = &[
        || {
            view! {
                <Button label="Button" role=styled::ButtonRole::Primary />
            }
        },
        || {
            view! {
                <Checkbox label="Check" checked=false />
            }
        },
        || {
            view! {
                <Switch on=false />
            }
        },
        || {
            view! {
                <Slider value=0.5 />
            }
        },
        || {
            view! {
                <TextInput value="Text" />
            }
        },
        || {
            view! {
                <SegmentedControl
                    options={view! {
                        <unstyled::ChoiceItem value="One" label="One" />
                        <unstyled::ChoiceItem value="Two" label="Two" />
                    }}
                    selected="One"
                />
            }
        },
        || {
            view! {
                <RadioGroup
                    options={view! {
                        <unstyled::ChoiceItem value="One" label="One" />
                        <unstyled::ChoiceItem value="Two" label="Two" />
                    }}
                    selected=Some("One")
                />
            }
        },
        || {
            view! {
                <ToggleButton label="Toggle" pressed=false />
            }
        },
        || {
            view! {
                <Disclosure title="Header" open=false>
                    <Text color=Color32::WHITE>"Content"</Text>
                </Disclosure>
            }
        },
        || {
            view! {
                <ActionRow label="Row">||
                    <Text color=Color32::WHITE>"Row"</Text>
                </ActionRow>
            }
        },
    ];
    for control in controls {
        let (document, [control]) = toolbar_of(|| [control()]);
        let mut harness = Harness::new(document);
        let initial = harness.frame(vec![]);
        let focused = harness.frame(vec![key_event(Key::Tab, true)]);
        let rings = |output: &crate::native::FrameOutput| {
            output.main().shapes().iter().filter(|shape| matches!(shape,
            crate::native::Shape::Rect { color, stroke_width, .. } if *color == styled::Theme::DARK.accent && *stroke_width == 2.0
        )).count()
        };
        assert!(
            rings(&focused) > rings(&initial),
            "{} has no focus ring",
            harness.document().node_kind(control)
        );
    }
}
