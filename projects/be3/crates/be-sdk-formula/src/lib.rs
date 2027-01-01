//! The formulas of database tables, without a UI: what is typed becomes a stored `Formula`
//! (`Book::read`), is shown again with today's names (`Book::show`), and is worked out
//! (`Book::value`), with no more worked out again after a change than depends on it.
//! projects/be3/guides/formulas.md says what a formula's text means.

mod book;
mod compile;
mod evaluate;
mod function;
mod text;
mod token;
mod value;

pub use book::{Book, Cell, Column, Place, Row, Source, Table};
pub use compile::{MAX_DEPTH, MAX_LENGTH};
pub use function::Function;
pub use text::{Going, MAX_ROWS_MADE, Shown, Span, SpanKind, Typed};
pub use value::{Error, Gone, Value};

#[cfg(test)]
mod tests;
