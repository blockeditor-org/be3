use std::cmp::Ordering;

use crate::book::{Book, Place};
use crate::compile::{Expression, Reference};
use crate::function::Function;
use crate::token::Operator;
use crate::value::{Error, Value, arithmetic, days_between, number_of, rounded};

/// What a part of a formula comes to: a value, or those of a column or a range, in its order.
#[derive(Clone, Debug)]
pub(crate) enum Lot {
    One(Value),
    Many(Vec<Value>),
}

impl From<Value> for Lot {
    fn from(value: Value) -> Self {
        Self::One(value)
    }
}

impl From<Error> for Lot {
    fn from(error: Error) -> Self {
        Self::One(Value::Error(error))
    }
}

impl Lot {
    fn all(self) -> Vec<Value> {
        match self {
            Self::One(value) => vec![value],
            Self::Many(values) => values,
        }
    }

    /// What a cell holds of it.
    pub fn single(self) -> Value {
        match self {
            Self::One(value) => value,
            Self::Many(mut values) if values.len() < 2 => values.pop().unwrap_or_default(),
            Self::Many(_) => Value::Error(Error::Many),
        }
    }
}

/// `of` each of the values of `lots`, a single one standing beside each of a list.
fn lifted<const N: usize>(lots: [Lot; N], of: impl Fn([&Value; N]) -> Value) -> Lot {
    let mut length = None;
    for lot in &lots {
        let Lot::Many(values) = lot else {
            continue;
        };
        if length.is_some_and(|length| length != values.len()) {
            return Error::Size.into();
        }
        length = Some(values.len());
    }
    let at = |index: usize| {
        of(std::array::from_fn(|lot| match &lots[lot] {
            Lot::One(value) => value,
            Lot::Many(values) => &values[index],
        }))
    };
    match length {
        None => at(0).into(),
        Some(length) => Lot::Many((0..length).map(at).collect()),
    }
}

fn operate(operator: Operator, a: &Value, b: &Value) -> Value {
    if let Some(error) = a.error().or(b.error()) {
        return Value::Error(error.clone());
    }
    let ordered = |wanted: fn(Ordering) -> bool| match a.order(b) {
        Ok(order) => Value::Bool(wanted(order)),
        Err(error) => Value::Error(error),
    };
    match operator {
        Operator::Equal => Value::Bool(a.same(b)),
        Operator::Different => Value::Bool(!a.same(b)),
        Operator::Less => ordered(Ordering::is_lt),
        Operator::LessOrEqual => ordered(Ordering::is_le),
        Operator::Greater => ordered(Ordering::is_gt),
        Operator::GreaterOrEqual => ordered(Ordering::is_ge),
        Operator::Join => Value::Text(a.text() + &b.text()),
        Operator::Plus => a.plus(b),
        Operator::Minus => a.minus(b),
        Operator::Times => arithmetic(a, b, |a, b| a * b),
        Operator::Over if b.number() == Ok(0.0) => match a.number() {
            Ok(_) => Value::Error(Error::Zero),
            Err(error) => Value::Error(error),
        },
        Operator::Over => arithmetic(a, b, |a, b| a / b),
        Operator::Power => arithmetic(a, b, f64::powf),
    }
}

/// Whether `value` is what `wanted` asks for: the same, or what a text such as `>5` says. A blank is
/// neither more nor less than anything.
fn meets(value: &Value, wanted: &Value) -> bool {
    const ASKED: [(&str, Operator); 6] = [
        ("<=", Operator::LessOrEqual),
        (">=", Operator::GreaterOrEqual),
        ("<>", Operator::Different),
        ("<", Operator::Less),
        (">", Operator::Greater),
        ("=", Operator::Equal),
    ];
    let Value::Text(text) = wanted else {
        return value.same(wanted);
    };
    let asked = ASKED.into_iter().find_map(|(sign, operator)| {
        let rest = text.strip_prefix(sign)?;
        Some((operator, rest.trim()))
    });
    let Some((operator, rest)) = asked else {
        return value.same(wanted);
    };
    let to = match rest {
        _ if rest.eq_ignore_ascii_case("TRUE") => Value::Bool(true),
        _ if rest.eq_ignore_ascii_case("FALSE") => Value::Bool(false),
        _ => number_of(rest).map_or_else(|| Value::Text(rest.to_owned()), Value::Number),
    };
    let is_order = !matches!(operator, Operator::Equal | Operator::Different);
    !(is_order && value.is_blank()) && operate(operator, value, &to) == Value::Bool(true)
}

/// Works out the formula of the cell `place`, whose every precedent is worked out.
pub(crate) struct Evaluator<'a> {
    pub book: &'a Book,
    pub place: Place,
}

impl Evaluator<'_> {
    pub fn lot(&self, expression: &Expression) -> Lot {
        match expression {
            Expression::Value(value) => value.clone().into(),
            Expression::Reference(reference) => self.referred(reference),
            Expression::Negative(of) => lifted([self.lot(of)], |[value]| {
                arithmetic(&Value::Blank, value, |zero, value| zero - value)
            }),
            Expression::Percent(of) => lifted([self.lot(of)], |[value]| {
                arithmetic(value, &Value::Blank, |value, _| value / 100.0)
            }),
            Expression::Chain(first, more) => more.iter().fold(self.lot(first), |a, (by, b)| {
                lifted([a, self.lot(b)], |[a, b]| operate(*by, a, b))
            }),
            Expression::Call(function, arguments) => self
                .call(*function, arguments)
                .unwrap_or_else(|error| error.into()),
        }
    }

    fn referred(&self, reference: &Reference) -> Lot {
        let referred = match reference {
            Reference::This(column) => Ok(self.book.beside(self.place, *column).into()),
            Reference::All(table, column) => {
                let places = self.book.column_places(*table, *column);
                places.map(|places| self.book.all_worked_out(places))
            }
            Reference::Cell(table, at) => Ok(self.book.worked_out(Place::of(*table, at)).into()),
            Reference::Range(table, from, to) => {
                let places = self.book.range_places(*table, from, to);
                places.map(|places| self.book.all_worked_out(places))
            }
            Reference::Choice(table, column, option) => self
                .book
                .choice(*table, *column, *option)
                .map(|name| Lot::One(Value::Named { id: *option, name })),
        };
        referred.unwrap_or_else(|error| error.into())
    }

    /// The values of an argument, or the first error among them.
    fn list(&self, argument: &Expression) -> Result<Vec<Value>, Error> {
        let values = self.lot(argument).all();
        match values.iter().find_map(Value::error) {
            Some(error) => Err(error.clone()),
            None => Ok(values),
        }
    }

    fn lists(&self, arguments: &[Expression]) -> Result<Vec<Value>, Error> {
        let lists: Result<Vec<_>, _> = arguments.iter().map(|one| self.list(one)).collect();
        Ok(lists?.into_iter().flatten().collect())
    }

    /// Whether one of the tests is `wanted`. Those after it are not looked at.
    fn any(&self, tests: &[Expression], wanted: bool) -> Result<bool, Error> {
        for test in tests {
            for value in self.lot(test).all() {
                if value.truth()? == wanted {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The values of `of` whose place in `among` meets what is asked for.
    fn met(&self, among: &Expression, is: &Expression, of: &Expression) -> Result<Lot, Error> {
        let among = self.list(among)?;
        let of = self.list(of)?;
        let wanted = self.lot(is).single();
        if let Some(error) = wanted.error() {
            return Err(error.clone());
        }
        if among.len() != of.len() {
            return Err(Error::Size);
        }
        let met = among.iter().zip(of);
        let met = met.filter(|(value, _)| meets(value, &wanted));
        Ok(Lot::Many(met.map(|(_, of)| of).collect()))
    }

    fn call(&self, function: Function, arguments: &[Expression]) -> Result<Lot, Error> {
        let value = match (function, arguments) {
            (
                Function::Sum
                | Function::Average
                | Function::Min
                | Function::Max
                | Function::Count
                | Function::Median,
                of,
            ) => together(function, self.lists(of)?)?,
            (Function::SumIf, [among, is, of]) => {
                Value::of_number(sum(&numbers(&self.met(among, is, of)?.all())))
            }
            (Function::CountIf, [among, is]) => {
                Value::Number(self.met(among, is, among)?.all().len() as f64)
            }
            (Function::AverageIf, [among, is, of]) => {
                average(&numbers(&self.met(among, is, of)?.all()))
            }
            (Function::Lookup, [find, among, give, otherwise @ ..]) => {
                return self.look_up(find, among, give, otherwise.first());
            }
            (Function::If, [test, then, otherwise @ ..]) => {
                return Ok(self.either(test, then, otherwise.first()));
            }
            (Function::And, tests) => Value::Bool(!self.any(tests, false)?),
            (Function::Or, tests) => Value::Bool(self.any(tests, true)?),
            (Function::Not, [test]) => {
                return Ok(lifted([self.lot(test)], |[test]| match test.truth() {
                    Ok(held) => Value::Bool(!held),
                    Err(error) => Value::Error(error),
                }));
            }
            (Function::Round, [number, places @ ..]) => {
                let places = places.first().map(|places| self.lot(places));
                let lots = [self.lot(number), places.unwrap_or(Value::Blank.into())];
                return Ok(lifted(lots, |[number, places]| {
                    arithmetic(number, places, rounded)
                }));
            }
            (Function::Abs, [number]) => {
                return Ok(lifted([self.lot(number)], |[number]| {
                    arithmetic(number, &Value::Blank, |number, _| number.abs())
                }));
            }
            (Function::IfError, [of, otherwise]) => {
                let of = self.lot(of);
                let caught = |value: &Value| value.error().is_some_and(Error::is_caught);
                let any = match &of {
                    Lot::One(value) => caught(value),
                    Lot::Many(values) => values.iter().any(caught),
                };
                if !any {
                    return Ok(of);
                }
                return Ok(lifted([of, self.lot(otherwise)], |[of, otherwise]| {
                    let put = if caught(of) { otherwise } else { of };
                    put.clone()
                }));
            }
            (Function::Today, []) => Value::Date(self.book.today()),
            (Function::Days, [from, to]) => {
                let lots = [self.lot(from), self.lot(to)];
                return Ok(lifted(lots, |[from, to]| days_between(from, to)));
            }
            (Function::Month, [date]) => {
                return Ok(lifted([self.lot(date)], |[date]| date.month()));
            }
            (Function::Year, [date]) => return Ok(lifted([self.lot(date)], |[date]| date.year())),
            (Function::Concat, of) => {
                let texts = self.lists(of)?;
                Value::Text(texts.iter().map(Value::text).collect())
            }
            // `compile` lets no other number of arguments through.
            _ => return Err(Error::Syntax),
        };
        Ok(value.into())
    }

    fn look_up(
        &self,
        find: &Expression,
        among: &Expression,
        give: &Expression,
        otherwise: Option<&Expression>,
    ) -> Result<Lot, Error> {
        let (among, give) = (self.list(among)?, self.list(give)?);
        if among.len() != give.len() {
            return Err(Error::Size);
        }
        let missing = match otherwise {
            Some(otherwise) => self.lot(otherwise),
            None => Error::Missing.into(),
        };
        Ok(lifted([self.lot(find), missing], |[find, missing]| {
            if find.error().is_some() {
                return find.clone();
            }
            let at = among.iter().position(|value| value.same(find));
            at.map_or_else(|| missing.clone(), |at| give[at].clone())
        }))
    }

    fn either(&self, test: &Expression, then: &Expression, otherwise: Option<&Expression>) -> Lot {
        let otherwise = || otherwise.map_or(Value::Bool(false).into(), |one| self.lot(one));
        match self.lot(test) {
            Lot::One(test) => match test.truth() {
                Ok(true) => self.lot(then),
                Ok(false) => otherwise(),
                Err(error) => error.into(),
            },
            tests => lifted(
                [tests, self.lot(then), otherwise()],
                |[test, then, otherwise]| match test.truth() {
                    Ok(true) => then.clone(),
                    Ok(false) => otherwise.clone(),
                    Err(error) => Value::Error(error),
                },
            ),
        }
    }
}

/// What a function that makes one value of many makes of a list with no error in it.
fn together(function: Function, values: Vec<Value>) -> Result<Value, Error> {
    Ok(match function {
        Function::Sum => Value::of_number(sum(&numbers(&values))),
        Function::Average => average(&numbers(&values)),
        Function::Min => outermost(values, Ordering::Less)?,
        Function::Max => outermost(values, Ordering::Greater)?,
        Function::Count => count(&values),
        Function::Median => median(numbers(&values)),
        _ => return Err(Error::Syntax),
    })
}

impl Function {
    /// What the function makes of these values, as of a column that holds them.
    pub fn over(self, values: Vec<Value>) -> Value {
        let error = values.iter().find_map(Value::error).cloned();
        let result = error.map_or_else(|| together(self, values), Err);
        result.unwrap_or_else(Value::Error)
    }
}

fn numbers(values: &[Value]) -> Vec<f64> {
    let values = values.iter();
    values
        .filter_map(|value| match value {
            Value::Number(number) => Some(*number),
            _ => None,
        })
        .collect()
}

fn sum(numbers: &[f64]) -> f64 {
    numbers.iter().fold(0.0, |sum, number| sum + number)
}

fn average(numbers: &[f64]) -> Value {
    match numbers.len() {
        0 => Value::Error(Error::Zero),
        count => Value::of_number(sum(numbers) / count as f64),
    }
}

fn median(mut numbers: Vec<f64>) -> Value {
    numbers.sort_by(f64::total_cmp);
    let half = numbers.len() / 2;
    Value::of_number(match numbers.len() {
        0 => 0.0,
        count if count % 2 == 1 => numbers[half],
        _ => numbers[half - 1] / 2.0 + numbers[half] / 2.0,
    })
}

fn count(values: &[Value]) -> Value {
    Value::Number(values.iter().filter(|value| !value.is_blank()).count() as f64)
}

/// The first or last of the numbers, or of the dates, of `values`.
fn outermost(values: Vec<Value>, wanted: Ordering) -> Result<Value, Error> {
    let mut found = None;
    for value in values {
        if !matches!(value, Value::Number(_)) && !value.is_moment() {
            continue;
        }
        let further = match &found {
            Some(found) => value.order(found)? == wanted,
            None => true,
        };
        if further {
            found = Some(value);
        }
    }
    Ok(found.unwrap_or(Value::Number(0.0)))
}
