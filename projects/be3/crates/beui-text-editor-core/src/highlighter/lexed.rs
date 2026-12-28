use std::ops::Range;
use std::sync::{Arc, Mutex};

use super::{Language, SynHlColorScope as Scope, rust, toml, zig};
use crate::TextChanges;

/// What a line is read in the light of, from the lines before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct State {
    pub(super) inside: Inside,
    /// What the next name is, after a word that declares it.
    pub(super) declared: Option<Scope>,
    /// How many of TOML's arrays are open: a `[` at the start of a line in one is no header.
    pub(super) arrays: u32,
    /// How many of TOML's inline tables are, in which a line may begin with a name.
    pub(super) tables: u32,
    /// What a blank at the start of the line looks like: what is before it.
    before: Option<Scope>,
}

/// What began on a line before and has not ended yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Inside {
    #[default]
    Code,
    Comment {
        depth: u32,
        doc: bool,
    },
    Text {
        raw: bool,
        hashes: u32,
    },
    /// Three of these quotes.
    Quotes(u8),
}

impl Language {
    /// Reads one line, with the newline that ends it, into the scope of each byte. A blank
    /// looks like what is before it.
    fn line(self, bytes: &[u8], state: &mut State, scopes: &mut [Scope]) {
        match self {
            Self::Rust => rust::line(bytes, state, scopes),
            Self::Zig => zig::line(bytes, state, scopes),
            Self::Toml => toml::line(bytes, state, scopes),
            Self::Markdown | Self::RichText => unreachable!("{self:?} is not read by its lines"),
        }
        let mut before = state.before.unwrap_or(Scope::Unstyled);
        for (byte, scope) in bytes.iter().zip(scopes) {
            match byte.is_ascii_whitespace() {
                true => *scope = before,
                false => before = *scope,
            }
        }
        state.before = Some(before);
    }

    /// The scopes of the lines of `bytes`, up to one that starts `most` bytes in or later.
    fn lines(self, bytes: &[u8], state: &mut State, most: usize) -> Vec<Scope> {
        let mut scopes = Vec::with_capacity(most.min(bytes.len()));
        while scopes.len() < bytes.len() && scopes.len() < most {
            let start = scopes.len();
            let rest = &bytes[start..];
            let end = memchr::memchr(b'\n', rest).map_or(rest.len(), |newline| newline + 1);
            scopes.resize(start + end, Scope::Invalid);
            self.line(&rest[..end], state, &mut scopes[start..]);
        }
        scopes
    }

    pub(super) fn scopes(self, bytes: &[u8]) -> Vec<Scope> {
        self.lines(bytes, &mut State::default(), bytes.len())
    }
}

/// How many bytes of lines are held together, at least.
const PIECE: usize = 1024;

/// The colours of a text whose lines are read in order, as far as anyone has asked. An edit reads
/// again from the line it is on until what follows would be read as it was.
pub(super) struct LexedSource {
    pub(super) bytes: Arc<[u8]>,
    language: Language,
    pieces: Mutex<Pieces>,
}

/// Whole lines, one after another.
#[derive(Clone)]
struct Piece {
    start: usize,
    /// What its first line is read in the light of. As long as a piece before it is unread, this
    /// is only what it was.
    state: State,
    scopes: Option<Arc<[Scope]>>,
}

#[derive(Clone, Default)]
struct Pieces {
    held: Vec<Piece>,
    /// How many of them, from the first, are read.
    read: usize,
}

fn find(pieces: &[Piece], index: usize) -> usize {
    pieces.partition_point(|piece| piece.start <= index) - 1
}

impl Pieces {
    fn find(&self, index: usize) -> usize {
        find(&self.held, index)
    }

    /// Reads on until `end` is.
    fn read_to(&mut self, language: Language, bytes: &[u8], end: usize) {
        while let Some(piece) = self.held.get(self.read).filter(|piece| piece.start < end) {
            if piece.scopes.is_some() {
                self.read += 1;
                continue;
            }
            let start = piece.start;
            let mut state = piece.state;
            let rest = self.held.get(self.read + 1);
            let until = rest.map_or(bytes.len(), |next| next.start);
            // In two where both are whole ones.
            let most = match until - start < 2 * PIECE {
                true => until - start,
                false => PIECE,
            };
            let scopes = language.lines(&bytes[start..until], &mut state, most);
            let through = start + scopes.len();
            self.held[self.read].scopes = Some(scopes.into());
            self.read += 1;
            let unread = Piece {
                start: through,
                state,
                scopes: None,
            };
            match self.held.get_mut(self.read) {
                _ if through < until => self.held.insert(self.read, unread),
                Some(next) if next.state != state => *next = unread,
                _ => {}
            }
        }
    }
}

impl LexedSource {
    pub(super) fn new(language: Language, bytes: Arc<[u8]>) -> Self {
        Self {
            bytes,
            language,
            pieces: Mutex::new(Pieces {
                held: vec![Piece {
                    start: 0,
                    state: State::default(),
                    scopes: None,
                }],
                read: 0,
            }),
        }
    }

    /// The colours of `bytes`, which `changes` made of the text these are of.
    pub(super) fn after(&self, bytes: Arc<[u8]>, changes: &TextChanges) -> Self {
        let mut pieces = self.pieces().clone();
        // From the last, so those a change is in are where they were.
        let mut moved = pieces.held.len();
        for change in changes.iter().rev() {
            let first = find(&pieces.held[..moved], change.old.start);
            let last = find(&pieces.held[..moved], change.old.end);
            for piece in &mut pieces.held[last + 1..moved] {
                piece.start = piece.start - change.old.end + change.new.end;
            }
            moved = first + 1;
            pieces.held[first].scopes = None;
            pieces.held.drain(first + 1..=last);
            pieces.read = pieces.read.min(first);
        }
        Self {
            bytes,
            language: self.language,
            pieces: Mutex::new(pieces),
        }
    }

    pub(super) fn scopes_in(&self, range: Range<usize>) -> Vec<Scope> {
        let end = range.end.min(self.bytes.len());
        let mut scopes = Vec::with_capacity(end.saturating_sub(range.start));
        if range.start >= end {
            return scopes;
        }
        let mut pieces = self.pieces();
        pieces.read_to(self.language, &self.bytes, end);
        let first = pieces.find(range.start);
        for piece in &pieces.held[first..] {
            if piece.start >= end {
                break;
            }
            let held = piece.scopes.as_deref().expect("it was read up to the end");
            let from = range.start.saturating_sub(piece.start);
            scopes.extend_from_slice(&held[from..held.len().min(end - piece.start)]);
        }
        scopes
    }

    fn pieces(&self) -> std::sync::MutexGuard<'_, Pieces> {
        self.pieces.lock().expect("the pieces were poisoned")
    }
}

#[cfg(test)]
mod tests;
