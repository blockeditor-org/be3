use crate::contract::{Active, Backend};
use crate::reactive::Child;
use crate::reactive::Children;
use crate::reactive::Get;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::types::Align;
use crate::types::Direction;
use crate::types::ItemSize;
use crate::types::Justify;
pub use crate::types::tree::ListItem;
use crate::types::{Sizing, Sticky};

#[component]
pub fn List(
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    #[prop(default = Align::Stretch)] align: Prop<Align>,
    #[prop(default = Justify::Start)] justify: Prop<Justify>,
    #[prop(default = false)] wrap: Prop<bool>,
    spacing: Prop<f32>,
    children: Children<ListItem>,
) -> NodeId {
    Active::list(ListProps {
        direction,
        align,
        justify,
        wrap,
        spacing,
        children,
    })
}

/// What a core is handed to build a [`List`].
pub(crate) struct ListProps {
    pub(crate) direction: Prop<Direction>,
    pub(crate) align: Prop<Align>,
    pub(crate) justify: Prop<Justify>,
    pub(crate) wrap: Prop<bool>,
    pub(crate) spacing: Prop<f32>,
    pub(crate) children: Children<ListItem>,
}

/// Places one child of a `List` or `Stack` and decides how long it is along the list. A
/// plain node in a list is a `ListItem` with no props: as long as it measures. `grow`
/// takes a share of the length the other children leave, by weight against the siblings
/// that grow; `length` fixes it, and cannot be given with `grow`. `shrink` gives up length
/// by weight when the children overflow, down to `min`, and `max` caps the length either
/// way. `align` overrides the list's cross alignment for this child, and `gap` the spacing
/// before it. A `whole` child grows or shrinks to no less than what it holds needs. A child `sticky` to `Sticky::Start` stays at the start edge of what is visible of its list (the
/// nearest scroll around it) once scrolled past it, and goes with the list once the list's end
/// reaches it, and one sticky to `Sticky::End` stays at the end edge until it is scrolled to, as CSS `position: sticky` does; it is drawn, and takes presses, above the
/// rest of the list. A wrapping list sticks nothing, and breaks a line before a growing child
/// only once less than its `min` is left there, so text beside buttons wraps before they do.
/// Natively a list that holds a sticky child
/// is laid out again each frame its scroll moves: its direct children are offered their place
/// again and unchanged ones are reused, so put long content in one child (a list of its own)
/// rather than beside the sticky one. `rows_missing` marks a child that stands where rows are
/// missing (a button that reads earlier messages), which come in after it: the scroll that shows it
/// keeps the first thing it shows after it in place, so what is read stays where it is.
#[component]
pub fn ListItem(
    #[prop(default = 0.0)] grow: Prop<f32>,
    #[prop(default = None)] length: Prop<Option<f32>>,
    #[prop(default = 0.0)] min: Prop<f32>,
    #[prop(default = f32::INFINITY)] max: Prop<f32>,
    #[prop(default = 0.0)] shrink: Prop<f32>,
    #[prop(default = None)] align: Prop<Option<Align>>,
    #[prop(default = None)] gap: Prop<Option<f32>>,
    #[prop(default = false)] whole: Prop<bool>,
    #[prop(default = None)] sticky: Prop<Option<Sticky>>,
    #[prop(default = false)] rows_missing: Prop<bool>,
    children: Child,
) -> ListItem {
    let sizing = move || {
        let grow = grow.get();
        let size = match length.get() {
            Some(length) => {
                assert!(
                    grow == 0.0,
                    "a `ListItem` takes `length` or `grow`, not both"
                );
                ItemSize::Fixed(length)
            }
            None if grow > 0.0 => ItemSize::Grow(grow),
            None => ItemSize::Intrinsic,
        };
        Sizing {
            size,
            min: min.get(),
            max: max.get(),
            shrink: shrink.get(),
            align: align.get(),
            gap: gap.get(),
            whole: whole.get(),
            sticky: sticky.get(),
            rows_missing: rows_missing.get(),
        }
    };
    let fixed = [
        matches!(grow, Prop::Static(_)),
        matches!(length, Prop::Static(_)),
        matches!(min, Prop::Static(_)),
        matches!(max, Prop::Static(_)),
        matches!(shrink, Prop::Static(_)),
        matches!(align, Prop::Static(_)),
        matches!(gap, Prop::Static(_)),
        matches!(whole, Prop::Static(_)),
        matches!(sticky, Prop::Static(_)),
        matches!(rows_missing, Prop::Static(_)),
    ];
    let data = match fixed.iter().all(|fixed| *fixed) {
        true => Prop::Static(crate::reactive::untrack(sizing)),
        false => Prop::dynamic(sizing),
    };
    ListItem {
        node: children,
        data,
    }
}

/// An empty child of a `List` or `Stack` that grows: by default it takes the length the
/// other children leave, pushing the ones after it to the end. `grow` weighs it against
/// the siblings that also grow.
#[component]
pub fn Spacer(#[prop(default = 1.0)] grow: Prop<f32>) -> ListItem {
    ListItem {
        node: Active::spacer(),
        data: grow.map(|grow| match grow > 0.0 {
            true => ItemSize::Grow(grow).into(),
            false => Sizing::default(),
        }),
    }
}
