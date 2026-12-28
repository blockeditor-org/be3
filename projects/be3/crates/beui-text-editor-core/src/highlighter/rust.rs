use super::lexed::{Inside, State};
use super::{SynHlColorScope as Scope, identifier_end};

pub(super) fn chain_start_offset(kind: &str, source: &[u8]) -> usize {
    if !kind.ends_with("_item") {
        return 0;
    }
    let Some(rest) = source.strip_prefix(b"pub") else {
        return 0;
    };
    let mut offset = "pub".len();
    if rest.first() == Some(&b'(') {
        let Some(close) = rest.iter().position(|byte| *byte == b')') else {
            return 0;
        };
        offset += close + 1;
    }
    let spaces = source[offset..]
        .iter()
        .take_while(|byte| byte.is_ascii_whitespace())
        .count();
    if spaces == 0 { 0 } else { offset + spaces }
}

pub(super) fn line(bytes: &[u8], state: &mut State, scopes: &mut [Scope]) {
    let mut index = 0;
    while index < bytes.len() {
        match state.inside {
            Inside::Comment { depth, doc } => {
                index = comment_body(bytes, scopes, index, depth, doc, state);
                continue;
            }
            Inside::Text { raw, hashes } => {
                index = string_body(bytes, scopes, index, raw, hashes, state);
                continue;
            }
            Inside::Code | Inside::Quotes(_) => {}
        }
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(b"//") {
            index = line_comment(bytes, scopes, index);
            continue;
        }
        if bytes[index..].starts_with(b"/*") {
            index = block_comment(bytes, scopes, index, state);
            continue;
        }
        if byte == b'#'
            && let Some(end) = attribute_introducer(bytes, index)
        {
            scopes[index..end].fill(Scope::Keyword);
            index = end;
            continue;
        }
        if let Some(literal) = string_start(bytes, index) {
            index = string_literal(scopes, index, literal, state);
            continue;
        }
        if byte == b'\'' {
            index = quoted(bytes, scopes, index);
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' {
            index = word(bytes, scopes, index, &mut state.declared);
            continue;
        }
        if byte == b'(' && state.declared == Some(Scope::VariableFunction) {
            // A function's type, which has no name.
            state.declared = None;
        }
        if byte.is_ascii_digit() {
            index = number(bytes, scopes, index);
            continue;
        }
        scopes[index] = punctuation_scope(byte);
        index += 1;
    }
}

pub(super) fn line_comment(bytes: &[u8], scopes: &mut [Scope], start: usize) -> usize {
    let end = bytes[start..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |offset| start + offset);
    let line = &bytes[start..end];
    let doc = line.starts_with(b"///") && line.get(3) != Some(&b'/') || line.starts_with(b"//!");
    let marker_len = if doc { 3 } else { 2 };
    let (marker, body) = comment_scopes(doc);
    let split = (start + marker_len).min(end);
    scopes[start..split].fill(marker);
    scopes[split..end].fill(body);
    end
}

fn block_comment(bytes: &[u8], scopes: &mut [Scope], start: usize, state: &mut State) -> usize {
    let doc = match bytes.get(start + 2) {
        Some(b'*') => !matches!(bytes.get(start + 3), Some(b'*' | b'/')),
        marker => marker == Some(&b'!'),
    };
    let marker_len = if doc { 3 } else { 2 };
    let index = (start + marker_len).min(bytes.len());
    scopes[start..index].fill(comment_scopes(doc).0);
    state.inside = Inside::Comment { depth: 1, doc };
    index
}

fn comment_body(
    bytes: &[u8],
    scopes: &mut [Scope],
    mut index: usize,
    mut depth: u32,
    doc: bool,
    state: &mut State,
) -> usize {
    let (marker, body) = comment_scopes(doc);
    while index < bytes.len() && depth > 0 {
        let opens = bytes[index..].starts_with(b"/*");
        if opens || bytes[index..].starts_with(b"*/") {
            depth = if opens { depth + 1 } else { depth - 1 };
            scopes[index..index + 2].fill(marker);
            index += 2;
            continue;
        }
        scopes[index] = body;
        index += 1;
    }
    state.inside = match depth {
        0 => Inside::Code,
        _ => Inside::Comment { depth, doc },
    };
    index
}

const fn comment_scopes(doc: bool) -> (Scope, Scope) {
    if doc {
        (Scope::Keyword, Scope::MarkdownPlainText)
    } else {
        (Scope::Punctuation, Scope::Comment)
    }
}

fn attribute_introducer(bytes: &[u8], start: usize) -> Option<usize> {
    let mut end = start + 1;
    if bytes.get(end) == Some(&b'!') {
        end += 1;
    }
    if bytes.get(end) == Some(&b'[') {
        Some(end + 1)
    } else {
        None
    }
}

struct StringLiteral {
    prefix: usize,
    hashes: usize,
    raw: bool,
}

fn string_start(bytes: &[u8], start: usize) -> Option<StringLiteral> {
    let mut cursor = start;
    if matches!(bytes.get(cursor), Some(b'b' | b'c')) {
        cursor += 1;
    }
    let raw = bytes.get(cursor) == Some(&b'r');
    let mut hashes = 0;
    if raw {
        cursor += 1;
        while bytes.get(cursor) == Some(&b'#') {
            cursor += 1;
            hashes += 1;
        }
    }
    if bytes.get(cursor) != Some(&b'"') {
        return None;
    }
    Some(StringLiteral {
        prefix: cursor - start,
        hashes,
        raw,
    })
}

fn string_literal(
    scopes: &mut [Scope],
    start: usize,
    literal: StringLiteral,
    state: &mut State,
) -> usize {
    let quote = start + literal.prefix;
    scopes[start..quote - literal.hashes].fill(Scope::KeywordStorage);
    scopes[quote - literal.hashes..=quote].fill(Scope::Punctuation);
    state.inside = Inside::Text {
        raw: literal.raw,
        hashes: u32::try_from(literal.hashes).unwrap_or(u32::MAX),
    };
    quote + 1
}

pub(super) fn string_body(
    bytes: &[u8],
    scopes: &mut [Scope],
    mut index: usize,
    raw: bool,
    hashes: u32,
    state: &mut State,
) -> usize {
    let hashes = hashes as usize;
    while index < bytes.len() {
        let closes = bytes[index] == b'"'
            && bytes
                .get(index + 1..index + 1 + hashes)
                .is_some_and(|tail| tail.iter().all(|byte| *byte == b'#'));
        if closes {
            let end = index + 1 + hashes;
            scopes[index..end].fill(Scope::Punctuation);
            state.inside = Inside::Code;
            return end;
        }
        match bytes[index] {
            b'\\' if !raw => index = escape(bytes, scopes, index),
            b'{' | b'}' if !raw => index = format_placeholder(bytes, scopes, index),
            _ => {
                scopes[index] = Scope::LiteralString;
                index += 1;
            }
        }
    }
    index
}

fn escape(bytes: &[u8], scopes: &mut [Scope], start: usize) -> usize {
    scopes[start] = Scope::Punctuation;
    let mut index = start + 1;
    let Some(escape) = bytes.get(index).copied() else {
        return index;
    };
    scopes[index] = match escape {
        b'n' | b'r' | b't' | b'0' => Scope::Literal,
        b'\\' | b'\'' | b'"' => Scope::LiteralString,
        b'x' | b'u' => Scope::KeywordStorage,
        byte if byte.is_ascii_whitespace() => Scope::Punctuation,
        _ => Scope::Invalid,
    };
    index += 1;
    // Digits alone, as one that is still being typed must not take the quote after it.
    let mut digits = |index: usize, most: usize| {
        let digits = bytes[index..].iter().take(most);
        let digits = digits.take_while(|byte| byte.is_ascii_hexdigit() || **byte == b'_');
        let end = index + digits.count();
        scopes[index..end].fill(Scope::Literal);
        end
    };
    if escape == b'x' {
        index = digits(index, 2);
    } else if escape == b'u' && bytes.get(index) == Some(&b'{') {
        let end = digits(index + 1, usize::MAX);
        scopes[index] = Scope::Punctuation;
        index = end;
        if bytes.get(index) == Some(&b'}') {
            scopes[index] = Scope::Punctuation;
            index += 1;
        }
    }
    index
}

fn format_placeholder(bytes: &[u8], scopes: &mut [Scope], start: usize) -> usize {
    let doubled = bytes.get(start + 1) == Some(&bytes[start]);
    if bytes[start] == b'{' {
        scopes[start] = Scope::Punctuation;
        if doubled {
            scopes[start + 1] = Scope::LiteralString;
        }
    } else if doubled {
        scopes[start] = Scope::LiteralString;
        scopes[start + 1] = Scope::Punctuation;
    } else {
        scopes[start] = Scope::Punctuation;
    }
    if doubled { start + 2 } else { start + 1 }
}

pub(super) fn quoted(bytes: &[u8], scopes: &mut [Scope], start: usize) -> usize {
    if !is_character_literal(bytes, start) {
        let end = identifier_end(bytes, start + 1);
        scopes[start..end].fill(Scope::Keyword);
        return end;
    }
    scopes[start] = Scope::Punctuation;
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\'' => {
                scopes[index] = Scope::Punctuation;
                return index + 1;
            }
            b'\\' => index = escape(bytes, scopes, index),
            _ => {
                scopes[index] = Scope::LiteralString;
                index += 1;
            }
        }
    }
    index
}

fn is_character_literal(bytes: &[u8], start: usize) -> bool {
    match bytes.get(start + 1) {
        Some(b'\\') => true,
        Some(byte) if byte.is_ascii_alphanumeric() || *byte == b'_' => {
            bytes.get(start + 2) == Some(&b'\'')
        }
        Some(_) => true,
        None => false,
    }
}

fn word(
    bytes: &[u8],
    scopes: &mut [Scope],
    start: usize,
    declaration: &mut Option<Scope>,
) -> usize {
    let mut end = identifier_end(bytes, start);
    let token = std::str::from_utf8(&bytes[start..end]).unwrap_or_default();
    if token == "b" && bytes.get(end) == Some(&b'\'') {
        scopes[start..end].fill(Scope::KeywordStorage);
        return end;
    }
    if token == "r" && bytes.get(end) == Some(&b'#') {
        end = identifier_end(bytes, end + 1);
        let called = bytes.get(end) == Some(&b'(');
        let otherwise = [Scope::Variable, Scope::VariableFunction][usize::from(called)];
        scopes[start..end].fill(declaration.take().unwrap_or(otherwise));
        return end;
    }
    let scope = if let Some(declared) = declared_scope(token) {
        *declaration = Some(declared);
        Scope::KeywordStorage
    } else if token == "mut" {
        if *declaration == Some(Scope::Variable) {
            *declaration = Some(Scope::VariableMutable);
        }
        Scope::KeywordStorage
    } else if let Some(declared) = declaration.take() {
        declared
    } else if matches!(token, "true" | "false") {
        Scope::Literal
    } else if is_primitive(token) {
        Scope::KeywordPrimitiveType
    } else if is_keyword(token) {
        Scope::Keyword
    } else if bytes.get(end) == Some(&b'!') && bytes.get(end + 1) != Some(&b'=') {
        end += 1;
        Scope::VariableFunction
    } else if bytes.get(end) == Some(&b'(') {
        Scope::VariableFunction
    } else if is_constant_name(token) {
        Scope::VariableConstant
    } else if is_type_name(token) {
        Scope::KeywordPrimitiveType
    } else {
        Scope::Variable
    };
    scopes[start..end].fill(scope);
    end
}

fn number(bytes: &[u8], scopes: &mut [Scope], start: usize) -> usize {
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        let digit = byte.is_ascii_hexdigit() || matches!(byte, b'x' | b'o' | b'b' | b'_');
        let fraction = byte == b'.' && bytes.get(index + 1).is_some_and(u8::is_ascii_digit);
        let exponent = matches!(byte, b'+' | b'-') && matches!(bytes[index - 1], b'e' | b'E');
        if !(digit || fraction || exponent) {
            break;
        }
        index += 1;
    }
    scopes[start..index].fill(Scope::Literal);
    if index - start >= 2 && bytes[start] == b'0' && matches!(bytes[start + 1], b'x' | b'o' | b'b')
    {
        scopes[start..start + 2].fill(Scope::KeywordStorage);
    }
    index
}

fn punctuation_scope(byte: u8) -> Scope {
    if matches!(
        byte,
        b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'\\' | b'#'
    ) {
        Scope::Punctuation
    } else if matches!(byte, b'.' | b'|' | b':') {
        Scope::PunctuationImportant
    } else {
        Scope::Keyword
    }
}

fn declared_scope(token: &str) -> Option<Scope> {
    match token {
        "let" => Some(Scope::Variable),
        "const" | "static" => Some(Scope::VariableConstant),
        "fn" => Some(Scope::VariableFunction),
        _ => None,
    }
}

fn is_primitive(token: &str) -> bool {
    matches!(token, "bool" | "char" | "str" | "usize" | "isize")
        || token.strip_prefix(['i', 'u', 'f']).is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn is_constant_name(token: &str) -> bool {
    token.len() > 1
        && token.bytes().any(|byte| byte.is_ascii_uppercase())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_type_name(token: &str) -> bool {
    token.starts_with(|character: char| character.is_ascii_uppercase())
}

fn is_keyword(token: &str) -> bool {
    matches!(
        token,
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "macro_rules"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "type"
            | "union"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "yield"
    )
}
