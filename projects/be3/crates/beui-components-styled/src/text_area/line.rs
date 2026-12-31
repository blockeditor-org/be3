use be_lib_window_system::clip::Clip;
use beui_components_unstyled::{QuoteBar, TextLineHandle};
use beui_view::primitives::{Interactive, Layers};
use beui_view::reactive::*;
use beui_view::types::icons::ICON_COPY;
use beui_view::types::{Align, Align2, Direction, Sides};

use super::table::{TableFill, TableLines};
use super::{CODE_INSET, QUOTE_BAR_INSET, QUOTE_BAR_WIDTH, RULE_WIDTH};
use crate::button::Button;
use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::place::{AtPlace, Place};
use crate::text::{Text, TextColor, TextSize};
use crate::theme::use_theme;
use crate::tokens::{CornerSet, Padding, Size, Space};

const CODE_BLOCK_RADIUS: Radius = Radius::Row;
const QUOTE_BAR_RADIUS: Radius = Radius::Mark;
const COPY_INSET: Space = Space::Xs;

/// A line of a document: its text, and what stands behind and over it, each built only for a
/// line that has it.
#[component]
pub fn DocumentLine(line: TextLineHandle) -> NodeId {
    let look = line.look;
    let inner = create_memo(move || {
        let (above, below) = line.space.get();
        Padding::custom(Sides::new(
            line.left.get() + line.code_lead.get(),
            above,
            line.right.get() + line.code_padding.get(),
            below,
        ))
    });
    let table = create_memo(move || line.table.get().is_some());
    let text = line.text;
    view! {
        <Layers>
            <Show value={table}>
                <TableFill line />
            </Show>
            <Show value={move || look.get().code_block}>
                <CodeBackground line />
            </Show>
            <Frame padding=inner>{text}</Frame>
            <Show value={table}>
                <TableLines line />
            </Show>
            <Show value={line.opens_code()}>
                <CodeCorner line />
            </Show>
            <Show value={move || look.get().quote > 0}>
                <QuoteBars line />
            </Show>
            <Show value={move || look.get().rule}>
                <Rule line />
            </Show>
        </Layers>
    }
}

/// How far a code block's background stands out of its text's sides: nothing where the block
/// leaves room inside it (`TextLineHandle::code_padding`).
fn code_outset(line: TextLineHandle) -> f32 {
    match line.code_padding.get() > 0.0 {
        true => 0.0,
        false => CODE_INSET.min(line.left.get() + line.code_start.get()),
    }
}

/// The code block's background, drawn apart from the text from past any quote's gutter (whose
/// prefix the row lays over it), so a quoted code line's carets have room there.
#[component]
fn CodeBackground(line: TextLineHandle) -> NodeId {
    let look = line.look;
    let padding = create_memo(move || {
        let outset = code_outset(line);
        Padding::custom(Sides::new(
            line.left.get() + line.code_start.get() - outset,
            0.0,
            (line.right.get() - outset).max(0.0),
            0.0,
        ))
    });
    let corners = create_memo(move || {
        let look = look.get();
        CornerSet::new(
            !look.code_above,
            !look.code_above,
            !look.code_below,
            !look.code_below,
        )
    });
    // Solid on a panel too: the colours of its syntax are the theme's for it.
    let theme = use_theme();
    let shade = create_memo(move || theme.shade.get());
    view! {
        <Frame padding>
            <Frame fill={ColorRole::custom(shade)} radius=CODE_BLOCK_RADIUS corners />
        </Frame>
    }
}

/// The language of the code block a line opens, and the button that copies it.
#[component]
fn CodeCorner(line: TextLineHandle) -> NodeId {
    let language = line.code_language();
    let padding = create_memo(move || {
        let right = (line.right.get() - code_outset(line)).max(0.0) + COPY_INSET.px();
        let top = line.space.get().0 + COPY_INSET.px();
        Padding::custom(Sides::new(0.0, top, right, 0.0))
    });
    view! {
        <Frame padding align={Align2::new(Align::End, Align::Start)}>
            <List direction=Direction::Horizontal spacing=COPY_INSET align=Align::Center>
                <Text size=TextSize::Small color=TextColor::Muted>{language}</Text>
                <Interactive capture_presses=true press_focus=false>
                    <AtPlace place=Place::Row>||
                        <Button
                            icon_only=true
                            @test_id={format!("text.copy_code.{}", line.line.get_untracked())}
                            glyph={ICON_COPY.to_owned()}
                            label="Copy code"
                            on_click={move || copy(Clip::text(line.code_text()))}
                        />
                    </AtPlace>
                </Interactive>
            </List>
        </Frame>
    }
}

#[component]
fn QuoteBars(line: TextLineHandle) -> NodeId {
    let quotes = line.quotes();
    let indent = line.quote_indent();
    let width = create_memo(move || Size::Custom(indent.get()));
    let room = create_memo(move || {
        Padding::ZERO.left(QUOTE_BAR_INSET).right(Space::Custom(
            indent.get() - QUOTE_BAR_INSET.px() - QUOTE_BAR_WIDTH,
        ))
    });
    let padding = create_memo(move || Padding::ZERO.left(Space::Custom(line.column.get())));
    view! {
        <Frame padding>
            <List direction=Direction::Horizontal spacing=Space::None>
                <ForEach value={quotes}>|bar: QuoteBar|
                    <Frame width padding=room>
                        <Frame
                            fill=ColorRole::Accent
                            radius=QUOTE_BAR_RADIUS
                            corners={CornerSet::new(bar.opens, bar.opens, bar.closes, bar.closes)}
                        />
                    </Frame>
                </ForEach>
            </List>
        </Frame>
    }
}

#[component]
fn Rule(line: TextLineHandle) -> NodeId {
    let padding = create_memo(move || {
        Padding::ZERO
            .left(Space::Custom(line.left.get() + line.rule_start.get()))
            .right(Space::Custom(line.right.get() + line.rule_short.get()))
    });
    view! {
        <Frame padding align={Align2::new(Align::Stretch, Align::Center)}>
            <Frame height={Size::Custom(RULE_WIDTH)} fill=ColorRole::Border />
        </Frame>
    }
}
