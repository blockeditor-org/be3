use crate::frame::{ColorRole, Frame, Radius};
use beui_components_unstyled::{Progress as Bare, ProgressHandle};

use beui_view::primitives::Spacer;
use beui_view::reactive::NodeId;

use crate::list::List;
use crate::tokens::{Length, Size, Space};
use beui_view::reactive::*;
use beui_view::types::Direction;

const HEIGHT: Size = Size::Track;
const SEGMENT: f32 = 0.35;
const SLIVER: f32 = 0.00001;

pub const INLINE_PROGRESS_WIDTH: Size = Size::Xl;

/// Before the fill, the fill, the part past full, and after.
type Spans = (f32, f32, f32, f32);

#[component]
pub fn Progress(
    #[prop(default = None)] value: Prop<Option<f32>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = Length::FILL)] width: Prop<Length>,
    #[prop(default = ColorRole::Accent)] fill: Prop<ColorRole>,
    #[prop(default = ColorRole::Track)] track: Prop<ColorRole>,
    /// Lets the value pass 1 (a volume boosted past full): the part past 1 shows in the
    /// warning colour, and while the value is past 1 the bar ends at this, or at the value
    /// if that is more.
    past_full: Option<f32>,
) -> NodeId {
    view! {
        <Bare value label>|handle: ProgressHandle| {
            let ProgressHandle { value, phase } = handle;
            let spans = create_memo(move || match value.get() {
                Some(value) => value_spans(value, past_full),
                None => {
                    let phase = phase.get();
                    (phase * (1.0 - SEGMENT), SEGMENT, 0.0, (1.0 - phase) * (1.0 - SEGMENT))
                }
            });
            let share = move |span: fn(Spans) -> f32| {
                create_memo(move || span(spans.get()) + SLIVER)
            };
            let past = past_full.map(|_| view! {
                <ListItem grow={share(|spans| spans.2)}>
                    <Frame fill=ColorRole::Warning radius=Radius::Full />
                </ListItem>
            });
            let (width, fill, track) = (width, fill, track);
            view! {
                <Frame width height=HEIGHT fill=track radius=Radius::Full>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <Spacer grow={share(|spans| spans.0)} />
                        <ListItem grow={share(|spans| spans.1)}>
                            <Frame fill radius=Radius::Full />
                        </ListItem>
                        {past}
                        <Spacer grow={share(|spans| spans.3)} />
                    </List>
                </Frame>
            }
        }</Bare>
    }
}

fn value_spans(value: f32, past_full: Option<f32>) -> Spans {
    match past_full {
        Some(most) if value > 1.0 => {
            let end = value.max(most);
            let (full, past) = (1.0 / end, (value - 1.0) / end);
            (0.0, full, past, (1.0 - full - past).max(0.0))
        }
        _ => (0.0, value, 0.0, 1.0 - value),
    }
}

#[cfg(test)]
mod tests;
