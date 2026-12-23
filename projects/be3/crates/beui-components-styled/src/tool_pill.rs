use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::place::{Place, provide_place};
use crate::scroll::Scroll;
use crate::tokens::{Padding, Space};
use beui_components_unstyled::Toolbar;
use beui_view::primitives::Interactive;
use beui_view::types::{Align, Direction};

/// The fill of a toolbar band, which beui-dock-host's band is drawn with too.
pub const BAND_FILL: ColorRole = ColorRole::Surface;

/// The raised, rounded bar a floating set of tools sits in, or with `band` a flat
/// toolbar band. A press on it leaves the focus where it was (a text field in it
/// takes it), so its tools act on what is being edited; arrow keys move focus along
/// it. Offered less than it needs, it
/// lets `.shrink(..)` children narrow (through `least_length`) before it scrolls.
/// Placing it is the caller's.
#[component]
pub fn ToolPill(
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    #[prop(default = false)] band: Prop<bool>,
    #[prop(default = Space::Xs2)] spacing: Prop<Space>,
    #[prop(children)] children: Build<Children<ListItem>>,
) -> NodeId {
    provide_place(Place::Bar);
    let fill = create_memo(move || match band.get() {
        true => BAND_FILL,
        false => ColorRole::Control,
    });
    let border = create_memo(move || (!band.get()).then_some(Border::DEFAULT));
    let radius = create_memo(move || match band.get() {
        true => Radius::None,
        false => Radius::Full,
    });
    // The first and last tools stand further in than the rest of the bar's edge, clear of the
    // curve its ends are cut to.
    let padding = create_memo(move || match (band.get(), direction.get()) {
        (true, _) => Padding::all(Space::Xs),
        (false, Direction::Horizontal) => Padding::symmetric(Space::Md, Space::Xs),
        (false, Direction::Vertical) => Padding::symmetric(Space::Xs, Space::Md),
    });
    view! {
        <Interactive press_focus=false>
            <Frame fill={fill} border={border} radius={radius}>
                <List direction={direction} spacing=Space::None>
                    <ListItem shrink=1.0>
                        <Scroll direction={direction} fit=true>
                            <ListItem shrink=1.0>
                                <Frame padding={padding}>
                                    <Toolbar direction={direction}>
                                        <List
                                            direction={direction}
                                            align=Align::Center
                                            spacing={spacing}
                                            children={children.call()}
                                        />
                                    </Toolbar>
                                </Frame>
                            </ListItem>
                        </Scroll>
                    </ListItem>
                </List>
            </Frame>
        </Interactive>
    }
}
