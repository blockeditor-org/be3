use std::ops::Range;

use uuid::Uuid;

use crate::book::{Book, Cell, Place};
use crate::function::Function;
use crate::text::{column_names, distinct, named, named_values, quoted};
use crate::token::{Token, tokens, unfinished};
use crate::value::{Value, same_name};

/// How many names are suggested at most.
pub const MAX_SUGGESTED: usize = 7;

/// The names a word may be meant as, and where that stands in the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suggested {
    pub at: Range<usize>,
    pub names: Vec<Suggestion>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub name: String,
    /// What stands in the place of the word if it is taken.
    pub text: String,
    pub kind: SuggestionKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SuggestionKind {
    Column,
    /// What is in it follows.
    Table,
    Choice,
    /// The cell beside the title it goes by.
    Cell(Place),
    Function(Function),
}

/// The formula with the parentheses closed that were left open.
pub fn closed(typed: &str) -> String {
    let mut open = 0_usize;
    for (token, _) in tokens(typed) {
        match token {
            Token::Open => open += 1,
            Token::Close => open = open.saturating_sub(1),
            _ => {}
        }
    }
    typed.to_owned() + &")".repeat(open)
}

/// What stands before a `.` in the formula, and so may name a table: each has to be in the book for
/// it to be read.
pub fn mentioned(typed: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (token, at) in tokens(typed) {
        if !matches!(token, Token::Word(_) | Token::Unclosed) {
            continue;
        }
        let first = unfinished(&typed[at]).names.into_iter().next();
        let new = first.filter(|name| !names.iter().any(|held| same_name(held, name)));
        names.extend(new);
    }
    names
}

impl Book {
    /// What the word that ends at the `caret` of a formula typed in the table `own` may be meant
    /// as. `others` are tables that are not in the book, by name.
    pub fn suggested(&self, own: Uuid, typed: &str, caret: usize, others: &[String]) -> Suggested {
        let Some((token, at)) = tokens(&typed[..caret]).pop() else {
            return Suggested::default();
        };
        let word = &typed[at.clone()];
        let is_word = match token {
            Token::Word(word) => word.to.is_none(),
            Token::Unclosed => !word.starts_with('"'),
            _ => false,
        };
        if !is_word {
            return Suggested::default();
        }
        let word = unfinished(word);
        let asked = word.last.to_lowercase();
        let is_meant = |name: &str| {
            let name = name.to_lowercase();
            name.starts_with(&asked) || asked.chars().count() > 1 && name.contains(&asked)
        };
        let before = &typed[at.start..at.start + word.at];
        let mut names = match &word.names[..] {
            [] => self.suggested_first(own, others),
            [first] => self.suggested_in(own, first),
            [table, column] => match self.table_called(table) {
                Some(table) => self.choices(table, column),
                None => Vec::new(),
            },
            _ => Vec::new(),
        };
        names.retain(|suggestion| is_meant(&suggestion.name));
        for suggestion in &mut names {
            suggestion.text.insert_str(0, before);
        }
        names.retain(|suggestion| suggestion.text != typed[at.clone()]);
        names.truncate(MAX_SUGGESTED);
        Suggested { at, names }
    }

    /// The table of the book that a formula names so.
    pub fn table_called(&self, name: &str) -> Option<Uuid> {
        let tables = self.table_names();
        let mut tables = tables.into_iter();
        let (table, _) = tables.find(|(_, held)| same_name(held, name))?;
        Some(table)
    }

    fn suggested_first(&self, own: Uuid, others: &[String]) -> Vec<Suggestion> {
        let mut names = self.columns(own);
        let held = self.table_names();
        let of_book = held.iter().filter(|(table, _)| *table != own);
        let others = others.iter();
        let others = others.filter(|name| !held.iter().any(|(_, held)| same_name(held, name)));
        let tables = of_book.map(|(_, name)| name).chain(others);
        names.extend(tables.map(|name| Suggestion {
            name: name.clone(),
            text: quoted(name) + ".",
            kind: SuggestionKind::Table,
        }));
        names.extend(Function::ALL.into_iter().map(|function| Suggestion {
            name: function.name().to_owned(),
            text: format!("{}(", function.name()),
            kind: SuggestionKind::Function(function),
        }));
        names
    }

    /// What may follow `name` and a `.`: what is in the table it names, or the choices of the
    /// column.
    fn suggested_in(&self, own: Uuid, name: &str) -> Vec<Suggestion> {
        let Some(table) = self.table_called(name) else {
            return self.choices(own, name);
        };
        let Ok((_, held)) = self.sheet(table) else {
            return Vec::new();
        };
        let Some([title, value]) = named_values(held).filter(|_| table != own) else {
            return self.columns(table);
        };
        let rows = held.rows.iter().filter_map(|row| {
            let Some(Cell::Value(Value::Text(text))) = row.cells.get(&title) else {
                return None;
            };
            let name = text.trim().to_owned();
            (!name.is_empty()).then(|| Suggestion {
                text: quoted(&name),
                name,
                kind: SuggestionKind::Cell(Place {
                    table,
                    column: value,
                    row: row.id,
                }),
            })
        });
        rows.collect()
    }

    fn columns(&self, table: Uuid) -> Vec<Suggestion> {
        let Ok((_, held)) = self.sheet(table) else {
            return Vec::new();
        };
        let columns = column_names(held).into_iter();
        let columns = columns.map(|name| Suggestion {
            text: quoted(&name),
            name,
            kind: SuggestionKind::Column,
        });
        columns.collect()
    }

    fn choices(&self, table: Uuid, column: &str) -> Vec<Suggestion> {
        let Ok((_, held)) = self.sheet(table) else {
            return Vec::new();
        };
        let names = column_names(held);
        let at = names.iter().position(|name| same_name(name, column));
        let Some(at) = at else {
            return Vec::new();
        };
        let options = held.columns[at].options.iter();
        let options = distinct(options.map(|(_, name)| named(name, "Choice"))).into_iter();
        let options = options.map(|name| Suggestion {
            text: quoted(&name),
            name,
            kind: SuggestionKind::Choice,
        });
        options.collect()
    }
}
