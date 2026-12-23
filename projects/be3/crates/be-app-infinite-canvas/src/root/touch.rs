use be_sdk_beui::be_block::DisplaySettings;
use be_sdk_beui::beui::icons::ICON_POINTER_OFF;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{CanvasTouch, NodeId};
use be_sdk_beui::{Editor, LayeredSettings};

/// The choice whether fingers draw, asked for by its action and written once the settings it is kept
/// in were read.
#[derive(Clone, Copy)]
pub(crate) struct TouchChoice {
    asked: Signal<Option<CanvasTouch>>,
}

impl TouchChoice {
    pub(crate) fn new() -> Self {
        Self {
            asked: create_signal(None),
        }
    }

    pub(crate) fn action(self) -> Action {
        let preferences = use_preferences();
        Action::new("canvas.ignore-touch", "Ignore touch", move || {
            self.asked
                .set(Some(match preferences.get_untracked().canvas_touch {
                    CanvasTouch::On => CanvasTouch::Off,
                    CanvasTouch::Off => CanvasTouch::On,
                }));
        })
        .glyph(ICON_POINTER_OFF)
        .checked(create_memo(move || {
            preferences.get().canvas_touch == CanvasTouch::Off
        }))
        .register()
    }
}

#[component]
pub(crate) fn TouchSetting(editor: Editor, choice: TouchChoice) -> NodeId {
    let fallback = move |_: Pending| {
        view! {
            <Frame />
        }
    };
    view! {
        <Loading fallback>||
            <TouchWriter editor choice />
        </Loading>
    }
}

#[component]
fn TouchWriter(editor: Editor, choice: TouchChoice) -> NodeId {
    let settings = LayeredSettings::<DisplaySettings>::this_device(editor);
    let ready = settings.ready();
    let set = settings.setter(&DisplaySettings::canvas_touch_setting());
    create_effect(move || {
        if let Some(chosen) = choice.asked.get().filter(|_| ready.get()) {
            choice.asked.set(None);
            set.call(Some(chosen));
        }
    });
    view! {
        <Frame />
    }
}
