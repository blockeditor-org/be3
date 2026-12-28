use super::SynHlColorScope as Scope;
use super::lexed::{Inside, State};

pub(super) fn line(bytes: &[u8], state: &mut State, scopes: &mut [Scope]) {
    let mut index = match state.inside {
        Inside::Quotes(quote) => string_body(bytes, 0, scopes, quote, 3, state),
        _ => 0,
    };
    let mut line_start = index == 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        let at_line_start = std::mem::take(&mut line_start);
        if byte == b'#' {
            let end = line_end(bytes, index);
            scopes[index..end].fill(Scope::Comment);
            index = end;
            continue;
        }
        if at_line_start {
            // What was left open above, as while it is typed, ends here.
            match begins(bytes, index) {
                Some(Begins::Header) => (state.arrays, state.tables) = (0, 0),
                Some(Begins::Key) if state.tables == 0 => state.arrays = 0,
                Some(Begins::Key) | None => {}
            }
        }
        if byte == b'[' && at_line_start && state.arrays == 0 {
            index = header(bytes, index, scopes, state);
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            let end = string(bytes, index, scopes, state);
            if followed_by_equals(bytes, end) {
                scopes[index..end].fill(Scope::Variable);
            }
            index = end;
            continue;
        }
        if is_bare(byte) {
            let end = bare_end(bytes, index);
            let token = &bytes[index..end];
            let scope = if followed_by_equals(bytes, end) {
                Scope::Variable
            } else if is_value(token) {
                Scope::Literal
            } else {
                Scope::Invalid
            };
            scopes[index..end].fill(scope);
            index = end;
            continue;
        }
        match byte {
            b'[' => state.arrays = state.arrays.saturating_add(1),
            b']' => state.arrays = state.arrays.saturating_sub(1),
            b'{' => state.tables = state.tables.saturating_add(1),
            b'}' => state.tables = state.tables.saturating_sub(1),
            _ => {}
        }
        scopes[index] = match byte {
            b'=' => Scope::PunctuationImportant,
            b'[' | b']' | b'{' | b'}' | b',' | b'.' => Scope::Punctuation,
            _ => Scope::Invalid,
        };
        index += 1;
    }
}

fn is_value(token: &[u8]) -> bool {
    matches!(token, b"true" | b"false" | b"inf" | b"nan")
        || token[0].is_ascii_digit()
        || matches!(token[0], b'+' | b'-')
}

/// What a line begins that goes on with no array.
enum Begins {
    Header,
    Key,
}

/// What a line that starts like this begins: `[name` or `name =`, as a name is no value. A quoted
/// one is, so it is a name only with an `=` or a `.` after it.
fn begins(bytes: &[u8], line: usize) -> Option<Begins> {
    let opens = bytes[line..].iter();
    let opens = opens.take_while(|byte| matches!(byte, b'[' | b' ' | b'\t'));
    let start = line + opens.count();
    let headed = bytes[line..start].contains(&b'[');
    let (end, bare) = match bytes.get(start)? {
        quote @ (b'"' | b'\'') => {
            let mut within = bytes[start + 1..line_end(bytes, start)].iter();
            (start + 2 + within.position(|byte| byte == quote)?, false)
        }
        _ => (bare_end(bytes, start), true),
    };
    let named = match bare && headed {
        true => end > start,
        false => end > start && followed_by_equals(bytes, end),
    };
    match named && !(bare && is_value(&bytes[start..end])) {
        true if headed => Some(Begins::Header),
        true => Some(Begins::Key),
        false => None,
    }
}

fn is_bare(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'+')
}

fn bare_end(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && (is_bare(bytes[index]) || matches!(bytes[index], b':' | b'.')) {
        if bytes[index] == b'.' && !bytes[..index].last().is_some_and(u8::is_ascii_digit) {
            break;
        }
        index += 1;
    }
    index
}

fn line_end(bytes: &[u8], index: usize) -> usize {
    bytes[index..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |offset| index + offset)
}

fn followed_by_equals(bytes: &[u8], mut index: usize) -> bool {
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t') {
        index += 1;
    }
    matches!(bytes.get(index), Some(b'=' | b'.'))
}

fn header(bytes: &[u8], start: usize, scopes: &mut [Scope], state: &mut State) -> usize {
    let end = line_end(bytes, start);
    let mut index = start;
    while index < end {
        match bytes[index] {
            b'#' => {
                scopes[index..end].fill(Scope::Comment);
                return end;
            }
            b'"' | b'\'' => {
                let after = string(bytes, index, scopes, state);
                scopes[index..after].fill(Scope::KeywordStorage);
                index = after;
            }
            b'[' | b']' | b'.' => {
                scopes[index] = Scope::Punctuation;
                index += 1;
            }
            byte if byte.is_ascii_whitespace() => index += 1,
            _ => {
                scopes[index] = Scope::KeywordStorage;
                index += 1;
            }
        }
    }
    end
}

fn string(bytes: &[u8], start: usize, scopes: &mut [Scope], state: &mut State) -> usize {
    let quote = bytes[start];
    let triple = bytes[start..].starts_with(&[quote; 3]);
    let open = if triple { 3 } else { 1 };
    scopes[start..start + open].fill(Scope::Punctuation);
    if triple {
        state.inside = Inside::Quotes(quote);
    }
    string_body(bytes, start + open, scopes, quote, open, state)
}

fn string_body(
    bytes: &[u8],
    mut index: usize,
    scopes: &mut [Scope],
    quote: u8,
    open: usize,
    state: &mut State,
) -> usize {
    while index < bytes.len() {
        if open == 1 && bytes[index] == b'\n' {
            return index;
        }
        if bytes[index..].starts_with(&[quote; 3][..open]) {
            // Up to two quotes may stand before the three that end it.
            if open == 3 {
                let quotes = bytes[index..].iter().take(5);
                let within = quotes.take_while(|byte| **byte == quote).count() - open;
                scopes[index..index + within].fill(Scope::LiteralString);
                index += within;
            }
            scopes[index..index + open].fill(Scope::Punctuation);
            state.inside = Inside::Code;
            return index + open;
        }
        if quote == b'"' && bytes[index] == b'\\' {
            let escaped = (index + 2).min(bytes.len());
            scopes[index..escaped].fill(Scope::Literal);
            index = escaped;
            continue;
        }
        scopes[index] = Scope::LiteralString;
        index += 1;
    }
    index
}
