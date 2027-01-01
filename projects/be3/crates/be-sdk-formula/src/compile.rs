use be_type_database::database_view::ColumnRef;
use be_type_database::formula::{CellPlace, Formula, FormulaPiece, FormulaRows};
use uuid::Uuid;

use crate::function::Function;
use crate::token::{Operator, Token, tokens};
use crate::value::{Error, Gone, Value};

/// The bytes of text of the longest formula, a reference counting as one.
pub const MAX_LENGTH: usize = 8192;
/// How deep parentheses, calls and signs nest.
pub const MAX_DEPTH: usize = 64;

/// A formula ready to be worked out. A chain of operators is a list, so that it nests no deeper than
/// `MAX_DEPTH` allows however long it is.
#[derive(Debug)]
pub(crate) enum Expression {
    Value(Value),
    Reference(Reference),
    Negative(Box<Self>),
    Percent(Box<Self>),
    /// Operators of one binding, from the left.
    Chain(Box<Self>, Vec<(Operator, Self)>),
    Call(Function, Vec<Self>),
}

#[derive(Clone, Debug)]
pub(crate) enum Reference {
    /// Of the row the formula is worked out for.
    This(ColumnRef),
    All(Uuid, ColumnRef),
    Cell(Uuid, CellPlace),
    Range(Uuid, CellPlace, CellPlace),
    Choice(Uuid, ColumnRef, Uuid),
}

#[derive(Debug)]
pub(crate) struct Compiled {
    pub expression: Result<Expression, Error>,
    pub references: Vec<Reference>,
    pub is_of_today: bool,
}

/// `table` is the one the formula is in.
pub(crate) fn compile(formula: &Formula, table: Uuid) -> Compiled {
    let mut parser = Parser {
        words: words(formula, table),
        at: 0,
        depth: 0,
        references: Vec::new(),
        is_of_today: false,
    };
    let expression = match length(formula) > MAX_LENGTH {
        true => Err(Error::Limit),
        false => parser.whole(),
    };
    let used = expression.is_ok();
    Compiled {
        expression,
        references: match used {
            true => parser.references,
            false => Vec::new(),
        },
        is_of_today: used && parser.is_of_today,
    }
}

fn length(formula: &Formula) -> usize {
    let pieces = formula.pieces.iter();
    let lengths = pieces.map(|piece| match piece {
        FormulaPiece::Text(text) => text.len(),
        _ => 1,
    });
    lengths.sum()
}

enum Word {
    Token(Token),
    Reference(Reference),
}

fn words(formula: &Formula, own: Uuid) -> Vec<Word> {
    let mut words = Vec::new();
    for piece in &formula.pieces {
        let table = piece.table().unwrap_or(own);
        let reference = match piece {
            FormulaPiece::Text(text) => {
                let tokens = tokens(text).into_iter().map(|(token, _)| token);
                let tokens = tokens.filter(|token| *token != Token::Space);
                words.extend(tokens.map(Word::Token));
                continue;
            }
            FormulaPiece::Column(held) if held.rows == FormulaRows::This && table == own => {
                Reference::This(held.column)
            }
            FormulaPiece::Column(held) => Reference::All(table, held.column),
            FormulaPiece::Cell(held) => Reference::Cell(table, held.at),
            FormulaPiece::Range(held) => Reference::Range(table, held.from, held.to),
            FormulaPiece::Choice(held) => Reference::Choice(table, held.column, held.option),
        };
        words.push(Word::Reference(reference));
    }
    words
}

struct Parser {
    words: Vec<Word>,
    at: usize,
    depth: usize,
    references: Vec<Reference>,
    is_of_today: bool,
}

/// How many bindings operators have (`Operator::binding`).
const BINDINGS: u8 = 5;

impl Parser {
    fn whole(&mut self) -> Result<Expression, Error> {
        let whole = self.chain(0)?;
        match self.words.get(self.at) {
            None => Ok(whole),
            Some(_) => Err(self.misplaced()),
        }
    }

    /// Why what stands here, which belongs nowhere, can't be read.
    fn misplaced(&self) -> Error {
        match self.words.get(self.at) {
            None | Some(Word::Token(Token::Unclosed)) => Error::Incomplete,
            _ => Error::Syntax,
        }
    }

    fn eat(&mut self, token: &Token) -> bool {
        let eaten = matches!(self.words.get(self.at), Some(Word::Token(held)) if held == token);
        self.at += usize::from(eaten);
        eaten
    }

    fn chain(&mut self, binding: u8) -> Result<Expression, Error> {
        if binding == BINDINGS {
            return self.operand();
        }
        let first = self.chain(binding + 1)?;
        let mut more = Vec::new();
        while let Some(Word::Token(Token::Operator(operator))) = self.words.get(self.at) {
            let operator = *operator;
            if operator.binding() != binding {
                break;
            }
            self.at += 1;
            more.push((operator, self.chain(binding + 1)?));
        }
        Ok(match more.is_empty() {
            true => first,
            false => Expression::Chain(Box::new(first), more),
        })
    }

    /// An operand with its signs before it and each `%` after it.
    fn operand(&mut self) -> Result<Expression, Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        let operand = if self.eat(&Token::Operator(Operator::Minus)) {
            Expression::Negative(Box::new(self.operand()?))
        } else if self.eat(&Token::Operator(Operator::Plus)) {
            self.operand()?
        } else {
            let mut operand = self.atom()?;
            let mut percents = 0;
            while self.eat(&Token::Percent) {
                percents += 1;
                if self.depth + percents > MAX_DEPTH {
                    return Err(Error::Limit);
                }
                operand = Expression::Percent(Box::new(operand));
            }
            operand
        };
        self.depth -= 1;
        Ok(operand)
    }

    fn atom(&mut self) -> Result<Expression, Error> {
        let token = match self.words.get(self.at) {
            Some(Word::Reference(reference)) => {
                let reference = reference.clone();
                self.at += 1;
                self.references.push(reference.clone());
                return Ok(Expression::Reference(reference));
            }
            Some(Word::Token(token)) => token.clone(),
            None => return Err(Error::Incomplete),
        };
        let value = match token {
            Token::Number(number) => Value::Number(number),
            Token::Text(text) => Value::Text(text),
            Token::Bool(held) => Value::Bool(held),
            Token::Gone => Value::Error(Error::Gone(Gone::Word)),
            Token::Word(word) => return Err(Error::Name(word.text())),
            Token::Open => {
                self.at += 1;
                let inside = self.chain(0)?;
                return match self.eat(&Token::Close) {
                    true => Ok(inside),
                    false => Err(self.misplaced()),
                };
            }
            Token::Function(name) => {
                self.at += 1;
                return self.call(name);
            }
            // An operand is missing before it.
            Token::Close | Token::Comma => return Err(Error::Incomplete),
            _ => return Err(self.misplaced()),
        };
        self.at += 1;
        Ok(Expression::Value(value))
    }

    fn call(&mut self, name: String) -> Result<Expression, Error> {
        let function = Function::named(&name).ok_or(Error::Name(name))?;
        self.is_of_today |= function == Function::Today;
        self.eat(&Token::Open);
        let mut arguments = Vec::new();
        if !self.eat(&Token::Close) {
            loop {
                arguments.push(self.chain(0)?);
                if self.eat(&Token::Close) {
                    break;
                }
                if !self.eat(&Token::Comma) {
                    return Err(self.misplaced());
                }
            }
        }
        if arguments.len() < function.needs() {
            return Err(Error::Incomplete);
        }
        match arguments.len().checked_sub(1) {
            Some(last) if function.takes(last).is_none() => Err(Error::Syntax),
            _ => Ok(Expression::Call(function, arguments)),
        }
    }
}
