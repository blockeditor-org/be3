use std::ops::Range;

/// A word of a formula's text. What was typed and the texts that are stored have the same ones.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Space,
    Number(f64),
    /// What stands between the quotes.
    Text(String),
    Bool(bool),
    /// A name right before a `(`, in capitals.
    Function(String),
    Word(Word),
    Operator(Operator),
    Percent,
    Open,
    Close,
    Comma,
    /// `#REF`: something that is gone (`Gone::Word`).
    Gone,
    /// A `"` or `[` that is never closed.
    Unclosed,
    Bad,
}

/// What may name something: up to three names with a `.` between them, or what ends a range.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Word {
    pub parts: Vec<Part>,
    /// What follows a `:`.
    pub to: Option<String>,
}

impl Word {
    /// The word as it reads, without brackets.
    pub fn text(&self) -> String {
        let names: Vec<&str> = self.parts.iter().map(|part| part.name.as_str()).collect();
        let to = self.to.as_ref().map(|to| format!(":{to}"));
        names.join(".") + &to.unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    pub name: String,
    /// In `[` and `]`, where it is a name whatever it looks like.
    pub quoted: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operator {
    Equal,
    Different,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Join,
    Plus,
    Minus,
    Times,
    Over,
    Power,
}

impl Operator {
    /// How a formula has it, however it was typed.
    pub fn text(self) -> &'static str {
        match self {
            Self::Equal => "=",
            Self::Different => "<>",
            Self::Less => "<",
            Self::LessOrEqual => "<=",
            Self::Greater => ">",
            Self::GreaterOrEqual => ">=",
            Self::Join => "&",
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Times => "*",
            Self::Over => "/",
            Self::Power => "^",
        }
    }

    /// The higher binds tighter. Those of one binding go from the left, `^` too.
    pub fn binding(self) -> u8 {
        match self {
            Self::Equal
            | Self::Different
            | Self::Less
            | Self::LessOrEqual
            | Self::Greater
            | Self::GreaterOrEqual => 0,
            Self::Join => 1,
            Self::Plus | Self::Minus => 2,
            Self::Times | Self::Over => 3,
            Self::Power => 4,
        }
    }
}

pub(crate) fn tokens(text: &str) -> Vec<(Token, Range<usize>)> {
    let mut reader = Reader { text, at: 0 };
    let mut found = Vec::new();
    while let Some(next) = reader.peek() {
        let start = reader.at;
        let token = reader.token(next);
        found.push((token, start..reader.at));
    }
    found
}

/// A word as far as it is typed.
pub(crate) struct Unfinished {
    /// The names before its last `.`.
    pub names: Vec<String>,
    /// Where what follows that begins, and what it is, without brackets.
    pub at: usize,
    pub last: String,
}

pub(crate) fn unfinished(word: &str) -> Unfinished {
    let mut reader = Reader { text: word, at: 0 };
    let mut names = Vec::new();
    loop {
        let at = reader.at;
        match reader.part() {
            Some(part) if reader.eat(".") => names.push(part.name),
            _ => {
                let last = word[at..].trim_start_matches('[').trim_end_matches(']');
                return Unfinished {
                    names,
                    at,
                    last: last.to_owned(),
                };
            }
        }
    }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

fn starts_name(character: char) -> bool {
    character.is_alphabetic() || character == '_'
}

fn in_name(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn eat(&mut self, wanted: &str) -> bool {
        let eaten = self.rest().starts_with(wanted);
        if eaten {
            self.at += wanted.len();
        }
        eaten
    }

    fn take(&mut self, wanted: impl Fn(char) -> bool) -> String {
        let rest = self.rest();
        let end = rest.find(|character| !wanted(character));
        let taken = rest[..end.unwrap_or(rest.len())].to_owned();
        self.at += taken.len();
        taken
    }

    /// What stands until `close`, which is itself written twice: none if there is no `close`.
    fn quoted(&mut self, close: char) -> Option<String> {
        let mut held = String::new();
        loop {
            held.push_str(&self.take(|character| character != close));
            self.at += self.peek()?.len_utf8();
            if self.peek() != Some(close) {
                return Some(held);
            }
            held.push(close);
            self.at += close.len_utf8();
        }
    }

    fn token(&mut self, next: char) -> Token {
        if next.is_whitespace() {
            self.take(char::is_whitespace);
            return Token::Space;
        }
        let point = self.rest()[next.len_utf8()..]
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit());
        if next.is_ascii_digit() || next == '.' && point {
            return self.number();
        }
        if starts_name(next) || matches!(next, '[' | '$') {
            return self.word();
        }
        if self.eat("#REF") {
            return Token::Gone;
        }
        self.at += next.len_utf8();
        match next {
            '"' => self.quoted('"').map_or(Token::Unclosed, Token::Text),
            '=' => Token::Operator(Operator::Equal),
            '<' if self.eat(">") => Token::Operator(Operator::Different),
            '<' if self.eat("=") => Token::Operator(Operator::LessOrEqual),
            '<' => Token::Operator(Operator::Less),
            '>' if self.eat("=") => Token::Operator(Operator::GreaterOrEqual),
            '>' => Token::Operator(Operator::Greater),
            '&' => Token::Operator(Operator::Join),
            '+' => Token::Operator(Operator::Plus),
            '-' | '−' => Token::Operator(Operator::Minus),
            '*' | '×' => Token::Operator(Operator::Times),
            '/' | '÷' => Token::Operator(Operator::Over),
            '^' => Token::Operator(Operator::Power),
            '%' => Token::Percent,
            '(' => Token::Open,
            ')' => Token::Close,
            ',' | ';' => Token::Comma,
            _ => Token::Bad,
        }
    }

    fn number(&mut self) -> Token {
        let start = self.at;
        self.take(|character| character.is_ascii_digit());
        if self.eat(".") {
            self.take(|character| character.is_ascii_digit());
        }
        let before = self.at;
        if self.eat("e") || self.eat("E") {
            let _ = self.eat("+") || self.eat("-");
            if self.take(|character| character.is_ascii_digit()).is_empty() {
                self.at = before;
            }
        }
        let read = self.text[start..self.at].parse().ok();
        read.filter(|number: &f64| number.is_finite())
            .map_or(Token::Bad, Token::Number)
    }

    /// None where no name follows, or its `]` is missing.
    fn part(&mut self) -> Option<Part> {
        let quoted = self.eat("[");
        let name = match quoted {
            true => self.quoted(']')?.trim().to_owned(),
            false => self.take(|character| in_name(character) || character == '$'),
        };
        (quoted || !name.is_empty()).then_some(Part { name, quoted })
    }

    fn word(&mut self) -> Token {
        let Some(first) = self.part() else {
            return Token::Unclosed;
        };
        if !first.quoted {
            if self.rest().trim_start().starts_with('(') && !first.name.contains('$') {
                return Token::Function(first.name.to_uppercase());
            }
            for (word, held) in [("TRUE", true), ("FALSE", false)] {
                if first.name.eq_ignore_ascii_case(word) && !self.rest().starts_with('.') {
                    return Token::Bool(held);
                }
            }
        }
        let mut parts = vec![first];
        while parts.len() < 3 && self.rest().starts_with('.') {
            self.at += 1;
            match self.part() {
                Some(part) => parts.push(part),
                None => return Token::Unclosed,
            }
        }
        let before = self.at;
        let to = match self.eat(":") {
            true => self.take(|character| in_name(character) || character == '$'),
            false => String::new(),
        };
        if to.is_empty() {
            self.at = before;
        }
        Token::Word(Word {
            parts,
            to: (!to.is_empty()).then_some(to),
        })
    }
}
