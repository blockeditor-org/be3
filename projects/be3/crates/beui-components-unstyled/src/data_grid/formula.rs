//! A formula typed in a grid: what it names, pointed at rather than typed, and the names it may
//! go on with.

use std::fmt::Display;
use std::ops::Range;

use accesskit::{Node, Role};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{CursorIcon, Key, KeyPress, OverlayAnchor, Placement};

use super::over::Outlined;
use super::{GridArea, GridKey, GridSelection, Sheet};
use crate::Press;
use crate::layer_policy::LayerPolicy;
use crate::layer_stack::Overlay;
use crate::status::Status;

/// What a formula may be typed after for a cell pressed then to be named in it.
const BEFORE_A_NAME: &str = "=+-*/^&(,;<>";

/// What is in the field of a grid, and where the caret is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct GridTyping<R, C> {
    /// None of the field over a column's head, where the formula of all its cells is typed.
    pub row: Option<R>,
    pub column: C,
    pub text: String,
    /// None of a formula that the picked cell has and nobody types.
    pub caret: Option<usize>,
}

impl<R, C> GridTyping<R, C> {
    /// Whether it is a formula that is typed.
    pub fn is_formula(&self) -> bool {
        self.row.is_none() || self.text.starts_with('=')
    }
}

/// What of a formula names cells.
#[derive(Clone, Debug, PartialEq)]
pub struct GridReference {
    pub range: Range<usize>,
    /// Which colour it has, the same each time it names the same cells.
    pub color: usize,
    /// Those of its cells that are in the grid.
    pub areas: Vec<GridArea>,
}

/// A name that may stand in a formula.
#[derive(Clone, Debug, PartialEq)]
pub struct GridSuggestion {
    pub name: String,
    /// What goes by that name.
    pub about: String,
    /// What is typed if it is taken.
    pub text: String,
}

/// What there is to say of a formula.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridFormula {
    pub references: Vec<GridReference>,
    /// What of the text a suggestion takes the place of.
    pub word: Range<usize>,
    pub suggestions: Vec<GridSuggestion>,
    /// What it comes to, or why it comes to nothing.
    pub note: String,
    pub wrong: bool,
}

/// What is pressed to be named in a formula.
#[derive(Clone, Debug, PartialEq)]
pub enum GridNamed<C> {
    Cells(GridArea),
    Column(C),
}

/// What a grid whose cells may be worked out from formulas is told of them, each as it is typed,
/// its `=` first.
pub struct GridFormulas<R: 'static, C: 'static> {
    /// The formula of the cell, its column's where it has none of its own, or the column's.
    pub held: Func<(Option<R>, C), Option<String>>,
    pub read: Func<GridTyping<R, C>, GridFormula>,
    /// What these cells are called at the caret.
    pub named: Func<(GridTyping<R, C>, GridNamed<C>), Option<String>>,
}

impl<R, C> Clone for GridFormulas<R, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R, C> Copy for GridFormulas<R, C> {}

/// What the face of a name that is suggested is drawn from.
pub struct GridSuggestionHandle {
    pub suggestion: GridSuggestion,
    /// Whether it is the one that a key takes.
    pub highlighted: Memo<bool>,
}

/// What the face of what stands below the field of a formula is drawn from.
pub struct GridSuggestionsHandle {
    /// The names, one below another.
    pub names: NodeId,
    pub any: Memo<bool>,
    pub note: Memo<String>,
    pub wrong: Memo<bool>,
}

/// What of the text was last pointed at, and the text with it.
pub(super) type Pointed = Option<(Range<usize>, String)>;

impl<R: GridKey, C: GridKey> GridSelection<R, C> {
    /// The formula being typed, or else the picked cell's, and what there is to say of it.
    pub fn watch_formula(
        self,
        formulas: Option<GridFormulas<R, C>>,
    ) -> Memo<Option<(GridTyping<R, C>, GridFormula)>> {
        create_memo(move || {
            let formulas = formulas?;
            let typing = match self.typing.get() {
                Some(typing) => Some(typing).filter(GridTyping::is_formula),
                None => {
                    let picked = self.picked.get()?;
                    let is_alone = |area: &Option<GridArea>| Some(area.as_ref()?.is_cell());
                    let alone = self.area.with(is_alone) == Some(true);
                    let (row, column) = (Some(picked.row), picked.column.filter(|_| alone)?);
                    formulas.held.call((row, column)).map(|text| GridTyping {
                        row,
                        column,
                        caret: None,
                        text,
                    })
                }
            }?;
            let said = formulas.read.call(typing.clone());
            Some((typing, said))
        })
    }
}

impl<R: GridKey, C: GridKey> Sheet<R, C> {
    /// What of the formula typed a cell pressed now would take the place of.
    pub(super) fn watch_pointing(self) -> Memo<Option<Range<usize>>> {
        let (typing, pointed) = (self.selection.typing, self.pointed);
        let can = self.source.formulas.is_some();
        create_memo(move || {
            let typing = typing.get().filter(|typing| can && typing.is_formula())?;
            let pointed = pointed.get().filter(|(_, text)| *text == typing.text);
            if let Some((range, _)) = pointed {
                return Some(range);
            }
            let caret = typing.caret?;
            let before = typing.text.get(..caret)?;
            let in_text = before.matches('"').count() % 2 == 1;
            let before = before.trim_end();
            let can = before.is_empty() || before.ends_with(|last| BEFORE_A_NAME.contains(last));
            (can && !in_text).then_some(caret..caret)
        })
    }

    /// Names in the formula what is pressed, and returns whether one is typed that it can stand in.
    pub(super) fn point(&self, at: GridNamed<C>) -> bool {
        let Some(range) = self.pointing.get_untracked() else {
            return false;
        };
        let formulas = self
            .source
            .formulas
            .zip(self.selection.typing.get_untracked());
        let Some((formulas, typing)) = formulas else {
            return false;
        };
        let (before, after) = (&typing.text[..range.start], &typing.text[range.end..]);
        let at_caret = GridTyping {
            text: before.to_owned(),
            caret: Some(before.len()),
            ..typing
        };
        if let Some(name) = untrack(|| formulas.named.call((at_caret, at))) {
            let text = format!("{before}{name}{after}");
            self.pointed
                .set(Some((range.start..range.start + name.len(), text)));
            self.retype(range, &name);
        }
        true
    }

    fn retype(&self, range: Range<usize>, text: &str) {
        if let Some(field) = self.field.try_get() {
            field.replace(range, text);
        }
    }

    /// A key that the names suggested take before the field does.
    pub(super) fn over_suggestions(&self, press: KeyPress) -> bool {
        let count = self.formula.with_untracked(|formula| {
            let typed = self.selection.typing.with_untracked(Option::is_some);
            let formula = formula.as_ref().filter(|_| typed);
            formula.map_or(0, |formula| formula.suggestions.len())
        });
        if count == 0 || press.modifiers.shift {
            return false;
        }
        let (at, moved) = self.suggested.get_untracked();
        match press.key {
            Key::ArrowDown => self.suggested.set(((at + 1) % count, true)),
            Key::ArrowUp => self.suggested.set(((at + count - 1) % count, true)),
            Key::Tab => self.take_suggestion(at),
            Key::Enter if moved => self.take_suggestion(at),
            _ => return false,
        }
        true
    }

    fn take_suggestion(&self, at: usize) {
        let taken = self.formula.with_untracked(|formula| {
            let formula = formula.as_ref()?;
            let text = formula.suggestions.get(at)?.text.clone();
            Some((formula.word.clone(), text))
        });
        if let Some((word, text)) = taken {
            self.retype(word, &text);
        }
    }
}

/// A line around each of the cells that the formula typed names, or the picked cell's.
#[component]
pub(super) fn References<R, C>(sheet: Sheet<R, C>) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    let areas = create_memo(move || {
        sheet.formula.with(|formula| {
            let references = formula.iter().flat_map(|formula| &formula.references);
            let mut named = Vec::new();
            for reference in references {
                for area in &reference.areas {
                    let area = Named(area.clone(), reference.color);
                    if !named.contains(&area) {
                        named.push(area);
                    }
                }
            }
            named
        })
    });
    view! {
        <Layers>
            <ForEach value={areas}>|named: Named| {
                let Named(area, color) = named;
                view! {
                    <Outlined sheet area={create_memo(move || area.clone())}>
                        {sheet.face.reference.call(color)}
                    </Outlined>
                }
            }</ForEach>
        </Layers>
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Named(GridArea, usize);

/// What the formula typed in `field` may go on with, and what it comes to, below it.
#[component]
pub(super) fn Suggestions<R, C>(sheet: Sheet<R, C>, field: NodeRef) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let formula = sheet.formula;
    let of = move |formula: &Option<GridFormula>| formula.clone().unwrap_or_default();
    let names = create_memo(move || {
        let names = formula.with(|formula| of(formula).suggestions).into_iter();
        names.enumerate().map(Keyed::from).collect::<Vec<Keyed>>()
    });
    let any = create_memo(move || names.with(|names| !names.is_empty()));
    let note = create_memo(move || formula.with(|formula| of(formula).note));
    let wrong = create_memo(move || formula.with(|formula| of(formula).wrong));
    view! {
        <Layers>
            <Status said={note} />
            <Overlay
                anchor={OverlayAnchor::Node(field)}
                placement=Placement::BELOW_START
                policy=LayerPolicy::Pass
                contains_focus=false
                open=true
            >
                {sheet.face.suggestions.call(GridSuggestionsHandle {
                    names: view! {
                        <Names sheet names />
                    },
                    any,
                    note,
                    wrong,
                })}
            </Overlay>
        </Layers>
    }
}

/// A name where it stands among those suggested.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Keyed {
    at: usize,
    name: String,
    about: String,
    text: String,
}

impl From<(usize, GridSuggestion)> for Keyed {
    fn from((at, held): (usize, GridSuggestion)) -> Self {
        let GridSuggestion { name, about, text } = held;
        Self {
            at,
            name,
            about,
            text,
        }
    }
}

#[component]
fn Names<R, C>(sheet: Sheet<R, C>, names: Memo<Vec<Keyed>>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    component_accessibility(create_memo(|| {
        let mut node = Node::new(Role::ListBox);
        node.set_label("Suggestions");
        node
    }));
    view! {
        <List spacing=0.0>
            <ForEach value={names}>|name: Keyed|
                <Name sheet name />
            </ForEach>
        </List>
    }
}

#[component]
fn Name<R, C>(sheet: Sheet<R, C>, name: Keyed) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let Keyed {
        at,
        name,
        about,
        text,
    } = name;
    let highlighted = create_memo(move || sheet.suggested.get().0 == at);
    let said = format!("{name}, {about}");
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ListBoxOption);
        node.set_label(said.as_str());
        node.set_selected(highlighted.get());
        node
    }));
    let press = Press::new().on_click(move || sheet.take_suggestion(at));
    view! {
        <Interactive
            @test_id={sheet.part(format_args!("suggestion.{at}"))}
            press_focus=false
            cursor=CursorIcon::PointingHand
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_hover_change={move |inside: bool| {
                if inside {
                    sheet.suggested.update(|suggested| suggested.0 = at);
                }
            }}
        >
            {sheet.face.suggestion.call(GridSuggestionHandle {
                suggestion: GridSuggestion { name, about, text },
                highlighted,
            })}
        </Interactive>
    }
}
