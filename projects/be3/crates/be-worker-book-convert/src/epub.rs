//! An EPUB's container: its files, and what its package and table of contents say of the book.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

use be_worker_book::{Entry, Opened};
use percent_encoding::percent_decode_str;
use zip::ZipArchive;

use crate::xml::{self, Node};

/// The most bytes read of a document, whatever size it claims.
const DOCUMENT: u64 = 16 << 20;

const NO_EPUB: &str = "This file is not an EPUB, so it can't be read here.";
const PROTECTED: &str = "This book is copy-protected, so it can't be read here.";

/// The files that say how a protected book is opened.
const LICENCES: [&str; 3] = [
    "META-INF/rights.xml",
    "META-INF/sinf.xml",
    "META-INF/license.lcpl",
];

/// How fonts are obfuscated, IDPF's way and Adobe's, which protects nothing that is read.
const OBFUSCATED_FONTS: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];

/// An open book.
pub(crate) struct Epub {
    files: ZipArchive<Cursor<Vec<u8>>>,
    /// The documents of the spine: their paths, and their sizes as the zip's directory has them.
    chapters: Vec<(String, u64)>,
    /// Which of the chapters a path is.
    indices: HashMap<String, u32>,
    title: Option<String>,
    cover: Option<String>,
    language: Option<String>,
    right_to_left: bool,
    /// The paths of EPUB 3's table of contents and of EPUB 2's.
    contents: [Option<String>; 2],
}

impl Epub {
    /// The book `data` is, or a sentence that says why it can't be read.
    pub(crate) fn open(data: Vec<u8>) -> Result<Self, String> {
        let files = ZipArchive::new(Cursor::new(data)).map_err(|_| NO_EPUB)?;
        let mut epub = Self {
            files,
            chapters: Vec::new(),
            indices: HashMap::new(),
            title: None,
            cover: None,
            language: None,
            right_to_left: false,
            contents: [None, None],
        };
        if epub.protected() {
            return Err(PROTECTED.to_owned());
        }
        epub.read_package().ok_or(NO_EPUB)?;
        match epub.chapters.is_empty() {
            true => Err(NO_EPUB.to_owned()),
            false => Ok(epub),
        }
    }

    fn protected(&mut self) -> bool {
        if LICENCES.iter().any(|it| self.holds(it)) {
            return true;
        }
        let Some(encryption) = self.document("META-INF/encryption.xml") else {
            return false;
        };
        let mut methods = encryption
            .elements()
            .filter(|node| node.name == "encryptionmethod");
        methods.any(|it| !OBFUSCATED_FONTS.contains(&it.attribute("algorithm").unwrap_or_default()))
    }

    fn read_package(&mut self) -> Option<()> {
        let container = self.document("META-INF/container.xml");
        let named = container.as_ref().and_then(|container| {
            let file = container.find("rootfile")?;
            Some(file.attribute("full-path")?.to_owned())
        });
        let path = match named {
            Some(path) => path,
            None => {
                let mut names = self.files.file_names();
                names.find(|name| name.ends_with(".opf"))?.to_owned()
            }
        };
        let document = self.document(&path)?;
        let package = document.find("package")?;

        let said = |name: &str| {
            let mut all = package.find("metadata")?.elements();
            all.find_map(|node| node.line().filter(|_| node.name == name))
        };
        self.title = said("title");
        self.language = said("language");

        let mut paths = HashMap::new();
        let mut cover = None;
        for item in package.find("manifest")?.named("item") {
            let href = item.attribute("href").and_then(|href| resolve(&path, href));
            let Some((file, _)) = href.filter(|(file, _)| self.holds(file)) else {
                continue;
            };
            if item.says("properties", "cover-image") {
                cover = Some(file.clone());
            }
            if item.says("properties", "nav") {
                self.contents[0] = Some(file.clone());
            }
            if item.attribute("media-type") == Some("application/x-dtbncx+xml") {
                self.contents[1] = Some(file.clone());
            }
            paths.insert(item.attribute("id").unwrap_or_default(), file);
        }
        self.cover = cover.or_else(|| {
            let mut all = package.find("metadata")?.elements();
            let named = all.find(|meta| meta.attribute("name") == Some("cover"))?;
            paths.get(named.attribute("content")?).cloned()
        });

        let spine = package.find("spine")?;
        if let Some(toc) = spine.attribute("toc").and_then(|toc| paths.get(toc)) {
            self.contents[1] = Some(toc.clone());
        }
        self.right_to_left = spine.attribute("page-progression-direction") == Some("rtl");
        for item in spine.named("itemref") {
            let Some(file) = paths.get(item.attribute("idref").unwrap_or_default()) else {
                continue;
            };
            let index = self.chapters.len() as u32;
            if self.indices.contains_key(file) {
                continue;
            }
            let Ok(size) = self.files.by_name(file).map(|file| file.size()) else {
                continue;
            };
            self.indices.insert(file.clone(), index);
            self.chapters.push((file.clone(), size.min(DOCUMENT)));
        }
        Some(())
    }

    pub(crate) fn opened(&mut self) -> Opened {
        let contents = self.contents.clone().into_iter().flatten();
        let contents = contents.map(|path| self.entries(&path));
        let contents = contents.into_iter().find(|entries| !entries.is_empty());
        Opened {
            title: self.title.clone(),
            cover: self.cover.clone(),
            language: self.language.clone(),
            right_to_left: self.right_to_left,
            contents: contents.unwrap_or_default(),
            chapters: self.chapters.iter().map(|(_, size)| *size).collect(),
        }
    }

    /// The entries of the table of contents at `path`, either kind.
    fn entries(&mut self, path: &str) -> Vec<Entry> {
        let Some(document) = self.document(path) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let navs = || document.elements().filter(|node| node.name == "nav");
        let toc = navs().find(|nav| nav.says("epub:type", "toc"));
        if let Some(list) = toc.or_else(|| navs().next()).and_then(|nav| nav.find("ol")) {
            entries_of_list(list, 0, &mut found);
        } else if let Some(map) = document.find("navmap") {
            entries_of_points(map, 0, &mut found);
        }

        // An entry that leads nowhere has the place of the first one within it, or is none.
        let mut entries: Vec<Entry> = Vec::new();
        for (label, href, depth) in found.into_iter().rev() {
            let place = href
                .and_then(|href| self.chapter_at(path, href))
                .or_else(|| {
                    let next = entries.last().filter(|next| next.depth > depth)?;
                    Some((next.chapter, next.id.clone()))
                });
            if let Some((chapter, id)) = place {
                entries.push(Entry {
                    label,
                    depth,
                    chapter,
                    id,
                });
            }
        }
        entries.reverse();
        entries
    }

    /// The chapter, and the id in it, that `href` in the document at `from` leads to.
    pub(crate) fn chapter_at(&self, from: &str, href: &str) -> Option<(u32, Option<String>)> {
        let (path, id) = resolve(from, href)?;
        Some((*self.indices.get(&path)?, id))
    }

    /// The path in the book that `href` in the document at `from` means.
    pub(crate) fn path_at(&self, from: &str, href: &str) -> Option<String> {
        Some(resolve(from, href)?.0).filter(|path| self.holds(path))
    }

    /// The document that `href` in the one at `from` leads to, as text.
    pub(crate) fn text_at(&mut self, from: &str, href: &str) -> Option<String> {
        let path = self.path_at(from, href)?;
        Some(xml::decoded(&self.file(&path, DOCUMENT)?))
    }

    pub(crate) fn chapter_path(&self, index: u32) -> Option<&str> {
        let (path, _) = self.chapters.get(index as usize)?;
        Some(path)
    }

    fn holds(&self, path: &str) -> bool {
        self.files.index_for_name(path).is_some()
    }

    pub(crate) fn document(&mut self, path: &str) -> Option<Node> {
        Some(xml::read(&self.file(path, DOCUMENT)?))
    }

    /// The file at `path`, or its first `most` bytes; what of a damaged one can be read.
    pub(crate) fn file(&mut self, path: &str, most: u64) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let read = self
            .files
            .by_name(path)
            .ok()?
            .take(most)
            .read_to_end(&mut bytes);
        (read.is_ok() || !bytes.is_empty()).then_some(bytes)
    }
}

/// An entry's label, where it leads, and how many it lies within.
type Found<'a> = (String, Option<&'a str>, u32);

fn entries_of_list<'a>(list: &'a Node, depth: u32, found: &mut Vec<Found<'a>>) {
    for item in list.named("li") {
        let mut children = item.children.iter();
        let label = children.find(|node| !matches!(node.name.as_str(), "" | "ol"));
        if let Some((label, text)) = label.and_then(|label| Some((label, label.line()?))) {
            let link = match label.name.as_str() {
                "a" => Some(label),
                _ => label.find("a"),
            };
            found.push((text, link.and_then(|it| it.attribute("href")), depth));
        }
        for list in item.named("ol") {
            entries_of_list(list, depth + 1, found);
        }
    }
}

fn entries_of_points<'a>(map: &'a Node, depth: u32, found: &mut Vec<Found<'a>>) {
    for point in map.named("navpoint") {
        let content = point.named("content").next();
        if let Some(text) = point.named("navlabel").find_map(Node::line) {
            found.push((text, content.and_then(|it| it.attribute("src")), depth));
        }
        entries_of_points(point, depth + 1, found);
    }
}

/// Whether `href` begins with a scheme, as what lies outside the book does.
pub(crate) fn has_scheme(href: &str) -> bool {
    let scheme = href.split(['/', '?', '#']).next().unwrap_or_default();
    scheme.contains(':')
}

/// The path in the book, and the fragment, that `href` in the document at `from` means.
fn resolve(from: &str, href: &str) -> Option<(String, Option<String>)> {
    if has_scheme(href) {
        return None;
    }
    let decoded = |text: &str| percent_decode_str(text).decode_utf8_lossy().into_owned();
    let (path, id) = href.split_once('#').unwrap_or((href, ""));
    let id = Some(decoded(id)).filter(|id| !id.is_empty());
    let path = path.split('?').next().unwrap_or_default();
    if path.is_empty() {
        return Some((from.to_owned(), id));
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    if path.starts_with('/') {
        parts.clear();
    }
    let path = decoded(path);
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some((parts.join("/"), id))
}
