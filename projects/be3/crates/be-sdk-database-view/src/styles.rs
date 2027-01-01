//! What sets how the cells selected look.

use be_sdk_beui::beui::icons::{
    Glyph, ICON_BAN, ICON_BASELINE, ICON_BOLD, ICON_CIRCLE, ICON_COINS, ICON_DECIMALS_ARROW_LEFT,
    ICON_DECIMALS_ARROW_RIGHT, ICON_HASH, ICON_HIGHLIGHTER, ICON_ITALIC, ICON_PERCENT,
    ICON_TEXT_ALIGN_CENTER, ICON_TEXT_ALIGN_END, ICON_TEXT_ALIGN_START, ICON_TEXT_INITIAL,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Direction, Key, NodeId};
use be_sdk_database::{choice_color_label, use_choice_colors};
use be_sdk_ui_database::{CURRENCIES, MOST_DECIMALS, number_text};
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::ChoiceColor;
use be_type_database::style::{CellAlign, CellStyle, NumberFormat, NumberKind, StylePart};

use crate::table::{Line, TableView};

const ID: &str = "database-view.style";

/// How the cell looks that the selection began in, which is what the controls show. None with
/// nothing selected that takes another style.
fn shown(data: TableView) -> Memo<Option<CellStyle>> {
    create_memo(move || {
        let area = data.cells.area.get()?;
        let picked = data.cells.picked.get()?;
        let rows = data
            .lines
            .with(|lines| matches!(lines.get(area.rows.start), Some(Line::Row(_))));
        let column = picked.column?;
        let locked = match picked.row {
            Line::Row(row) => data.is_locked(row, column),
            Line::New(_) => false,
        };
        let styled = rows && !locked || data.cells.holds_whole_columns();
        let style = data.with_field(column, |field| {
            (!field.is_newer()).then(|| data.style(picked.row, field))
        });
        style?.filter(|_| styled && !data.table_read_only.get())
    })
}

/// What keys do to how the cells selected look.
pub(crate) fn style_actions(data: TableView) -> [ActionBuilder; 2] {
    let shown = shown(data);
    let on = move |read: fn(&CellStyle) -> bool| {
        create_memo(move || shown.with(|style| style.as_ref().is_some_and(read)))
    };
    let (bold, italic) = (on(|style| style.bold), on(|style| style.italic));
    let enabled = create_memo(move || shown.with(Option::is_some));
    let action =
        move |id: &str, label: &'static str, glyph, key, on: Memo<bool>, part: fn(bool) -> _| {
            Action::new(format!("{ID}.{id}"), label, move || {
                data.restyle(&part(!on.get_untracked()));
            })
            .glyph(glyph)
            .shortcut(Chord::ctrl(key))
            .checked(on)
            .enabled(enabled)
        };
    [
        action("bold", "Bold", ICON_BOLD, Key::B, bold, StylePart::Bold),
        action(
            "italic",
            "Italic",
            ICON_ITALIC,
            Key::I,
            italic,
            StylePart::Italic,
        ),
    ]
}

/// The controls of how the cells selected look, for a bar beside the table.
#[component]
pub fn CellStyles(data: TableView) -> NodeId {
    let shown = shown(data);
    let style = create_memo(move || shown.get().unwrap_or_default());
    let disabled = create_memo(move || shown.with(Option::is_none));
    let [bold, italic] = style_actions(data).map(ActionBuilder::detached);
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ToggleButton
                icon_only=true
                action={bold}
                @test_id={"database-view.style.bold"}
            />
            <ToggleButton
                icon_only=true
                action={italic}
                @test_id={"database-view.style.italic"}
            />
            <AlignButton data style disabled />
            <ColorButton
                chosen={create_memo(move || style.with(|style| style.color.clone()))}
                on_choose={move |color| data.restyle(&StylePart::Color(color))}
                disabled
                label="Text color"
                none="Usual color"
                glyph=ICON_BASELINE
                id="color"
            />
            <ColorButton
                chosen={create_memo(move || style.with(|style| style.highlight.clone()))}
                on_choose={move |color| data.restyle(&StylePart::Highlight(color))}
                disabled
                label="Highlight"
                none="No highlight"
                glyph=ICON_HIGHLIGHTER
                id="highlight"
            />
            <NumberButton data style disabled />
        </List>
    }
}

const ALIGNS: [(CellAlign, &str, &str, Glyph); 4] = [
    (
        CellAlign::Auto,
        "auto",
        "As the value has it",
        ICON_TEXT_INITIAL,
    ),
    (CellAlign::Start, "start", "Left", ICON_TEXT_ALIGN_START),
    (
        CellAlign::Center,
        "center",
        "Center",
        ICON_TEXT_ALIGN_CENTER,
    ),
    (CellAlign::End, "end", "Right", ICON_TEXT_ALIGN_END),
];

#[component]
fn AlignButton(data: TableView, style: Memo<CellStyle>, disabled: Memo<bool>) -> NodeId {
    let glyph = move || {
        let chosen = style.with(|style| style.align.clone());
        let mut aligns = ALIGNS.into_iter().skip(1);
        let chosen = aligns.find(|(align, ..)| *align == chosen);
        chosen.map_or(ICON_TEXT_INITIAL, |(.., glyph)| glyph)
    };
    view! {
        <Button
            icon_only=true
            glyph={move || Some(glyph())}
            label="Align"
            disabled={disabled}
            @test_id={format!("{ID}.align")}
            menu={view! {
                <ForEach value={(0..ALIGNS.len()).collect::<Vec<usize>>()}>|at: usize| {
                    let (align, id, label, glyph) = ALIGNS[at].clone();
                    let part = StylePart::Align(align);
                    let says = part.clone();
                    view! {
                        <MenuItem
                            label={label}
                            glyph={glyph}
                            radio=true
                            checked={move || Some(style.with(|style| style.says(&says)))}
                            @test_id={format!("{ID}.align.{id}")}
                            on_click={move || data.restyle(&part)}
                        />
                    }
                }</ForEach>
            }}
        />
    }
}

/// A button whose menu chooses one of the colours that have names, or none.
#[component]
fn ColorButton(
    chosen: Memo<Option<ChoiceColor>>,
    on_choose: Callback<Option<ChoiceColor>>,
    disabled: Memo<bool>,
    label: &'static str,
    none: &'static str,
    glyph: Glyph,
    id: &'static str,
) -> NodeId {
    let colors = use_choice_colors();
    view! {
        <Button
            icon_only=true
            glyph={glyph}
            label={label}
            disabled={disabled}
            @test_id={format!("{ID}.{id}")}
            menu={view! {
                <MenuItem
                    label={none}
                    glyph=ICON_BAN
                    radio=true
                    checked={move || Some(chosen.with(Option::is_none))}
                    @test_id={format!("{ID}.{id}.none")}
                    on_click={move || on_choose.call(None)}
                />
                <ForEach value={ChoiceColor::ALL.to_vec()}>|color: ChoiceColor| {
                    let (label, name) = (choice_color_label(&color), color.name());
                    let (drawn, held) = (color.clone(), color.clone());
                    view! {
                        <MenuItem
                            label={label}
                            glyph=ICON_CIRCLE
                            glyph_color={move || Some(colors.get(&drawn))}
                            radio=true
                            checked={move || Some(chosen.with(|chosen| chosen.as_ref() == Some(&held)))}
                            @test_id={format!("{ID}.{id}.{name}")}
                            on_click={move || on_choose.call(Some(color.clone()))}
                        />
                    }
                }</ForEach>
            }}
        />
    }
}

/// How many digits the cell that the selection began in shows after the point.
fn decimals_shown(data: TableView, format: &NumberFormat) -> u8 {
    let number = untrack(|| {
        let picked = data.cells.picked.get()?;
        let Line::Row(row) = picked.row else {
            return None;
        };
        match data.row(row)?.value(picked.column?) {
            Some(DatabaseValue::Number(number)) => Some(*number),
            _ => None,
        }
    });
    let text = number_text(number.unwrap_or(1.0), format);
    let digits = text.split_once('.').map_or(0, |(_, rest)| {
        rest.bytes().filter(u8::is_ascii_digit).count()
    });
    u8::try_from(digits).unwrap_or(MOST_DECIMALS)
}

/// A button whose menu says how the numbers are written.
#[component]
fn NumberButton(data: TableView, style: Memo<CellStyle>, disabled: Memo<bool>) -> NodeId {
    let format = create_memo(move || style.with(|style| style.number.clone()));
    let is = move |kind: NumberKind| move || Some(format.with(|format| format.kind == kind));
    let choose = move |kind: NumberKind| {
        data.restyle(&StylePart::Number(NumberFormat::of(kind)));
    };
    let show = move |by: i8| {
        let format = format.get_untracked();
        let decimals = decimals_shown(data, &format).saturating_add_signed(by);
        data.restyle(&StylePart::Number(NumberFormat {
            decimals: Some(decimals.min(MOST_DECIMALS)),
            ..format
        }));
    };
    // How one of a later build shows its digits is not known here.
    let later = move || {
        matches!(
            format.with(|format| format.kind.clone()),
            NumberKind::Later(_)
        )
    };
    let amount = move || {
        matches!(
            format.with(|format| format.kind.clone()),
            NumberKind::Currency(_)
        )
    };
    view! {
        <Button
            icon_only=true
            glyph=ICON_HASH
            label="Number format"
            disabled={disabled}
            @test_id={format!("{ID}.number")}
            menu={view! {
                <MenuItem
                    label="Plain"
                    detail="1234.5"
                    glyph=ICON_HASH
                    radio=true
                    checked={is(NumberKind::Plain)}
                    @test_id={format!("{ID}.number.plain")}
                    on_click={move || choose(NumberKind::Plain)}
                />
                <MenuItem
                    label="Percent"
                    detail="12%"
                    glyph=ICON_PERCENT
                    radio=true
                    checked={is(NumberKind::Percent)}
                    @test_id={format!("{ID}.number.percent")}
                    on_click={move || choose(NumberKind::Percent)}
                />
                <MenuItem
                    label="Currency"
                    glyph=ICON_COINS
                    radio=true
                    checked={move || Some(amount())}
                    @test_id={format!("{ID}.number.currency")}
                >
                    <ForEach value={(0..CURRENCIES.len()).collect::<Vec<usize>>()}>|at: usize| {
                        let (code, name) = (CURRENCIES[at].code, CURRENCIES[at].name);
                        let kind = NumberKind::Currency(code.to_owned());
                        view! {
                            <MenuItem
                                label={name}
                                detail={code}
                                radio=true
                                checked={is(kind.clone())}
                                @test_id={format!("{ID}.number.currency.{code}")}
                                on_click={move || choose(kind.clone())}
                            />
                        }
                    }</ForEach>
                </MenuItem>
                <MenuItem
                    label="Group thousands"
                    separated=true
                    disabled={later}
                    checked={move || Some(format.with(|format| format.grouped))}
                    @test_id={format!("{ID}.number.grouped")}
                    on_click={move || {
                        let format = format.get_untracked();
                        data.restyle(&StylePart::Number(NumberFormat {
                            grouped: !format.grouped,
                            ..format
                        }));
                    }}
                />
                <MenuItem
                    label="More decimals"
                    glyph=ICON_DECIMALS_ARROW_RIGHT
                    then=MenuThen::Stay
                    disabled={later}
                    @test_id={format!("{ID}.number.more")}
                    on_click={move || show(1)}
                />
                <MenuItem
                    label="Fewer decimals"
                    glyph=ICON_DECIMALS_ARROW_LEFT
                    then=MenuThen::Stay
                    disabled={later}
                    @test_id={format!("{ID}.number.fewer")}
                    on_click={move || show(-1)}
                />
            }}
        />
    }
}
