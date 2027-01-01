/// A function a formula may call. What one does never changes: another gets another name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Function {
    Sum,
    Average,
    Min,
    Max,
    Count,
    Median,
    SumIf,
    CountIf,
    AverageIf,
    Lookup,
    If,
    And,
    Or,
    Not,
    Round,
    Abs,
    IfError,
    Today,
    Days,
    Month,
    Year,
    Concat,
}

/// What a column of the formula's own table is as an argument.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Takes {
    /// All its rows.
    Many,
    /// This row.
    One,
    /// What it is to the function this one is an argument of, or this row.
    Either,
}

use Takes::{Either, Many, One};

struct Signature {
    name: &'static str,
    arguments: &'static str,
    takes: &'static [Takes],
    /// How many have to be there.
    needs: usize,
    /// Whether the last may be there any number of times.
    repeats: bool,
}

const fn signature(
    name: &'static str,
    arguments: &'static str,
    takes: &'static [Takes],
    needs: usize,
) -> Signature {
    Signature {
        name,
        arguments,
        takes,
        needs,
        repeats: false,
    }
}

const fn repeating(name: &'static str, arguments: &'static str, takes: Takes) -> Signature {
    Signature {
        name,
        arguments,
        takes: match takes {
            Many => &[Many],
            One => &[One],
            Either => &[Either],
        },
        needs: 1,
        repeats: true,
    }
}

impl Function {
    pub const ALL: [Self; 22] = [
        Self::Sum,
        Self::Average,
        Self::Min,
        Self::Max,
        Self::Count,
        Self::Median,
        Self::SumIf,
        Self::CountIf,
        Self::AverageIf,
        Self::Lookup,
        Self::If,
        Self::And,
        Self::Or,
        Self::Not,
        Self::Round,
        Self::Abs,
        Self::IfError,
        Self::Today,
        Self::Days,
        Self::Month,
        Self::Year,
        Self::Concat,
    ];

    const fn signature(self) -> Signature {
        match self {
            Self::Sum => repeating("SUM", "numbers…", Many),
            Self::Average => repeating("AVERAGE", "numbers…", Many),
            Self::Min => repeating("MIN", "numbers…", Many),
            Self::Max => repeating("MAX", "numbers…", Many),
            Self::Count => repeating("COUNT", "values…", Many),
            Self::Median => repeating("MEDIAN", "numbers…", Many),
            Self::SumIf => signature("SUMIF", "where, is, sum", &[Many, One, Many], 3),
            Self::CountIf => signature("COUNTIF", "where, is", &[Many, One], 2),
            Self::AverageIf => signature("AVERAGEIF", "where, is, average", &[Many, One, Many], 3),
            Self::Lookup => signature(
                "LOOKUP",
                "find, in, give, otherwise",
                &[Either, Many, Many, Either],
                3,
            ),
            Self::If => signature("IF", "test, then, otherwise", &[Either, Either, Either], 2),
            Self::And => repeating("AND", "tests…", Either),
            Self::Or => repeating("OR", "tests…", Either),
            Self::Not => signature("NOT", "test", &[Either], 1),
            Self::Round => signature("ROUND", "number, places", &[Either, Either], 1),
            Self::Abs => signature("ABS", "number", &[Either], 1),
            Self::IfError => signature("IFERROR", "value, otherwise", &[Either, Either], 2),
            Self::Today => signature("TODAY", "", &[], 0),
            Self::Days => signature("DAYS", "from, to", &[Either, Either], 2),
            Self::Month => signature("MONTH", "date", &[Either], 1),
            Self::Year => signature("YEAR", "date", &[Either], 1),
            Self::Concat => repeating("CONCAT", "texts…", Either),
        }
    }

    pub fn name(self) -> &'static str {
        self.signature().name
    }

    /// What it takes, in words, for who is typing it.
    pub fn arguments(self) -> &'static str {
        self.signature().arguments
    }

    pub fn named(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|function| function.name().eq_ignore_ascii_case(name))
    }

    pub(crate) fn needs(self) -> usize {
        self.signature().needs
    }

    /// What it takes at `index`, none past its last argument.
    pub(crate) fn takes(self, index: usize) -> Option<Takes> {
        let signature = self.signature();
        let last = signature.takes.last().filter(|_| signature.repeats);
        signature.takes.get(index).or(last).copied()
    }
}
