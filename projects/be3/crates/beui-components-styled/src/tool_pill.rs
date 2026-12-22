use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::scroll::Scroll;
use crate::tokens::Space;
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
    children: Children<ListItem>,
) -> NodeId {
    let fill = create_memo(move || match band.get() {
        true => BAND_FILL,
        false => ColorRole::Control,
    });
    let border = create_memo(move || (!band.get()).then_some(Border::DEFAULT));
    let radius = create_memo(move || match band.get() {
        true => Radius::None,
        false => Radius::Full,
    });
    view! {
        <Interactive press_focus=false>
            <Frame fill={fill} border={border} radius={radius}>
                <List direction={direction} spacing=Space::None>
                    <ListItem shrink=1.0>
                        <Scroll direction={direction} fit=true>
                            <ListItem shrink=1.0>
                                <Frame padding=Space::Xs>
                                    <Toolbar direction={direction}>
                                        <List
                                            direction={direction}
                                            align=Align::Center
                                            spacing={spacing}
                                            children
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
