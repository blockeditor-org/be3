use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Badge, TextAlign};

use crate::text::{Icon, Text, TextColor, TextSize};
use crate::tooltip::Tooltip;

/// A small, quiet icon beside what it marks, which says what it means to a pointer over it. What
/// it stands in says the same to a screen reader.
#[component]
pub fn BadgeIcon(badge: ReadSignal<Badge>) -> NodeId {
    view! {
        <Tooltip label={move || badge.with(|badge| badge.label.clone())}>
            <Text size=TextSize::Sm color=TextColor::Muted align=TextAlign::Center>
                <Icon glyph={move || Some(badge.with(|badge| badge.glyph))} />
            </Text>
        </Tooltip>
    }
}
