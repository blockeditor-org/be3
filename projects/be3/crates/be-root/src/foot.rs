//! Where the root's notices lie: in the middle of its window's foot, clear of what is used there.

use beui::Rect;
use beui::styled::TOAST_MARGIN;

/// How far down a window `height` high, `covered` of it at its foot, the toasts lie, which take the
/// room of `stack` along the window: above each of the controls `kept` at the foot that they would
/// cover. One that starts in the upper half of what is not covered is not at the foot.
pub fn foot(height: f32, covered: f32, stack: Rect, kept: &[Rect]) -> f32 {
    let needed = stack.height() + TOAST_MARGIN.px();
    let open = height - covered;
    let mut foot = open;
    let beside = |rect: &&Rect| rect.left() < stack.right() && rect.right() > stack.left();
    let mut kept: Vec<&Rect> = (kept.iter().filter(beside))
        .filter(|rect| rect.top() > open / 2.0)
        .collect();
    kept.sort_by(|one, other| other.bottom().total_cmp(&one.bottom()));
    for rect in kept {
        if rect.bottom() > foot - needed {
            foot = foot.min(rect.top());
        }
    }
    foot
}
