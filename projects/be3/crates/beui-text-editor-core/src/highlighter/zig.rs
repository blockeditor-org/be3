use super::lexed::{Inside, State};
use super::rust::string_body;
use super::{SynHlColorScope as Scope, identifier_end};

pub(super) fn chain_start_offset(kind: &str, source: &[u8]) -> usize {
    if kind.contains("function_declaration") && source.starts_with(b"pub ") {
        4
    } else {
        0
    }
}

pub(super) fn line(bytes: &[u8], state: &mut State, scopes: &mut [Scope]) {
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(b"//") {
            let end = bytes[index..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |offset| index + offset);
            let doc =
                bytes[index..end].starts_with(b"///") || bytes[index..end].starts_with(b"//!");
            let punctuation_len = if doc { 3 } else { 2 };
            for scope in &mut scopes[index..(index + punctuation_len).min(end)] {
                *scope = if doc {
                    Scope::Keyword
                } else {
                    Scope::Punctuation
                };
            }
            for scope in &mut scopes[(index + punctuation_len).min(end)..end] {
                *scope = if doc {
                    Scope::MarkdownPlainText
                } else {
                    Scope::Comment
                };
            }
            index = end;
            continue;
        }
        if bytes[index] == b'"' {
            scopes[index] = Scope::Punctuation;
            index = string_body(bytes, scopes, index + 1, false, 0, state);
            // One left open ends with its line.
            state.inside = Inside::Code;
            continue;
        }
        if bytes[index] == b'@' {
            let end = identifier_end(bytes, index + 1);
            scopes[index..end].fill(Scope::Keyword);
            index = end;
            continue;
        }
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let end = identifier_end(bytes, index);
            let token = std::str::from_utf8(&bytes[index..end]).unwrap_or_default();
            let scope = if matches!(token, "const" | "var" | "fn") {
                state.declared = Some(match token {
                    "var" => Scope::PunctuationImportant,
                    "fn" => Scope::VariableFunction,
                    _ => Scope::VariableConstant,
                });
                Scope::KeywordStorage
            } else if let Some(scope) = state.declared.take() {
                scope
            } else if matches!(token, "true" | "false" | "null" | "undefined") {
                Scope::Literal
            } else if is_primitive(token) {
                Scope::KeywordPrimitiveType
            } else if is_keyword(token) {
                Scope::Keyword
            } else {
                Scope::Variable
            };
            scopes[index..end].fill(scope);
            index = end;
            continue;
        }
        if bytes[index].is_ascii_digit() {
            let start = index;
            index += 1;
            while index < bytes.len()
                && (bytes[index].is_ascii_hexdigit()
                    || matches!(bytes[index], b'x' | b'o' | b'b' | b'_' | b'.'))
            {
                index += 1;
            }
            scopes[start..index].fill(Scope::Literal);
            if index - start >= 2
                && bytes[start] == b'0'
                && matches!(bytes[start + 1], b'x' | b'o' | b'b')
            {
                scopes[start..start + 2].fill(Scope::KeywordStorage);
            }
            continue;
        }
        scopes[index] = if matches!(
            bytes[index],
            b'\'' | b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'\\'
        ) {
            Scope::Punctuation
        } else if matches!(bytes[index], b'.' | b'|') {
            Scope::PunctuationImportant
        } else {
            Scope::Keyword
        };
        index += 1;
    }
}

fn is_primitive(kind: &str) -> bool {
    matches!(
        kind,
        "void"
            | "bool"
            | "usize"
            | "isize"
            | "type"
            | "anytype"
            | "comptime_int"
            | "comptime_float"
    ) || kind.strip_prefix(['i', 'u', 'f']).is_some_and(|digits| {
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn is_keyword(kind: &str) -> bool {
    matches!(
        kind,
        "align"
            | "allowzero"
            | "and"
            | "anyframe"
            | "anytype"
            | "asm"
            | "async"
            | "await"
            | "break"
            | "catch"
            | "comptime"
            | "continue"
            | "defer"
            | "else"
            | "enum"
            | "errdefer"
            | "error"
            | "export"
            | "extern"
            | "for"
            | "if"
            | "inline"
            | "linksection"
            | "noalias"
            | "noinline"
            | "nosuspend"
            | "opaque"
            | "or"
            | "orelse"
            | "packed"
            | "pub"
            | "resume"
            | "return"
            | "struct"
            | "suspend"
            | "switch"
            | "test"
            | "threadlocal"
            | "try"
            | "union"
            | "unreachable"
            | "usingnamespace"
            | "volatile"
            | "while"
    )
}
