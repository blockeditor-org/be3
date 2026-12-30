use be_block_content::be_block_model::Document;
use be_block_content::blob::{Blob, BlobKind};
use be_block_content::plain::{extension, extension_of, media_type_of};
use be_block_content::{BlockContent, Root};
use be_sdk_type_api::PlainFile;

pub trait FileForm: BlockContent {
    const ANY_FILE: bool = false;

    fn to_file(&self) -> Option<PlainFile>;

    fn from_file(current: Option<&Self>, name: &str, bytes: Vec<u8>, client: u64) -> Option<Self>;

    /// A block's first content made of a file named `name` the host stored as `part`, its
    /// bytes left in the store: none for a form made only of a file's bytes.
    fn of_stored_file(_name: &str, _part: be_lib_parts::PartRef) -> Option<Self> {
        None
    }

    fn claims(name: &str, first: &[u8]) -> bool;
}

/// A blob made only of a file someone chose for a block of it, which claims none itself
/// (`Registration::made_of_file`).
pub trait ChosenFile: BlobKind {
    /// The content of a file named `name` the host stored as `part`, its bytes left there.
    fn of_chosen(name: &str, part: be_lib_parts::PartRef) -> Blob<Self>
    where
        Self: Sized;
}

/// The content of a `ChosenFile`.
pub trait MadeOfFile: BlockContent {
    fn made_of(name: &str, part: be_lib_parts::PartRef) -> Self;
}

impl<K: ChosenFile> MadeOfFile for Blob<K> {
    fn made_of(name: &str, part: be_lib_parts::PartRef) -> Self {
        K::of_chosen(name, part)
    }
}

pub trait BlobFile: BlobKind {
    const ANY_FILE: bool = false;

    /// The extensions its files have, lowercase and without the dot, as a file picker filters
    /// them (`FileFilter`); each is in `plain::media_type_of`'s table.
    const FILE_EXTENSIONS: &'static [&'static str];

    /// The media types a file picker offers for it (`image/*`).
    const MIME_TYPES: &'static [&'static str];

    /// The header of a file named `name`, which a kind makes from the name alone, so a file
    /// whose bytes stay in the store (`from_stored`) has the same header as one read whole.
    fn header(name: &str) -> Self::Header;

    /// The content of a file named `name`, its header as `header` makes it: how every importer
    /// (a file picker, "Import a file…", `FileForm::from_file`) makes one.
    fn from_file(name: impl AsRef<str>, bytes: Vec<u8>) -> Blob<Self>
    where
        Self: Sized,
    {
        Blob::new(Self::header(name.as_ref()), bytes)
    }

    /// The content of a file named `name` the host stored as `part`, a file dropped on an editor
    /// (be-sdk's `StoredFile`): its header as `header` makes it, its bytes left in the store
    /// (`Blob::stored`), so a block made of it reuses the part.
    fn from_stored(name: impl AsRef<str>, part: be_lib_parts::PartRef) -> Blob<Self>
    where
        Self: Sized,
    {
        Blob::stored(Self::header(name.as_ref()), part)
    }

    /// The media type of a file of this header that begins with `first`.
    fn media_type(header: &Self::Header, first: &[u8]) -> String;

    fn claims(name: &str, first: &[u8]) -> bool;
}

pub trait DocumentFile: Root {
    const ANY_FILE: bool = false;

    fn to_file(content: &Document<Self>) -> Vec<u8>;

    fn file_type(_: &Document<Self>) -> (String, &'static str) {
        (String::new(), "application/octet-stream")
    }

    fn from_file(
        current: Option<&Document<Self>>,
        name: &str,
        bytes: Vec<u8>,
        client: u64,
    ) -> Option<Document<Self>>;

    fn claims(name: &str, first: &[u8]) -> bool;
}

impl<K: BlobFile> FileForm for Blob<K> {
    const ANY_FILE: bool = K::ANY_FILE;

    fn to_file(&self) -> Option<PlainFile> {
        let name = K::name(self.header()).trim();
        let media_type = match K::media_type(self.header(), self.data()) {
            media_type if media_type.is_empty() => media_type_of(name).to_owned(),
            media_type => media_type,
        };
        let extension = match extension(name) {
            extension if extension.is_empty() => extension_of(&media_type).to_owned(),
            extension => extension,
        };
        Some(PlainFile {
            bytes: self.data().to_vec(),
            name: (!name.is_empty()).then(|| name.to_owned()),
            extension,
            media_type,
        })
    }

    fn from_file(_: Option<&Self>, name: &str, bytes: Vec<u8>, _: u64) -> Option<Self> {
        Some(K::from_file(name, bytes))
    }

    fn claims(name: &str, first: &[u8]) -> bool {
        K::claims(name, first)
    }

    fn of_stored_file(name: &str, part: be_lib_parts::PartRef) -> Option<Self> {
        Some(K::from_stored(name, part))
    }
}

impl<R: DocumentFile> FileForm for Document<R> {
    const ANY_FILE: bool = R::ANY_FILE;

    fn to_file(&self) -> Option<PlainFile> {
        let (extension, media_type) = R::file_type(self);
        Some(PlainFile {
            bytes: R::to_file(self),
            name: None,
            extension,
            media_type: media_type.to_owned(),
        })
    }

    fn from_file(current: Option<&Self>, name: &str, bytes: Vec<u8>, client: u64) -> Option<Self> {
        R::from_file(current, name, bytes, client)
    }

    fn claims(name: &str, first: &[u8]) -> bool {
        R::claims(name, first)
    }
}

pub(crate) fn to_file<C: FileForm>(bytes: &[u8]) -> Result<Option<PlainFile>, String> {
    Ok(C::decode(bytes)
        .map_err(|error| error.to_string())?
        .to_file())
}

pub(crate) fn of_stored<C: FileForm>(
    name: &str,
    part: be_lib_parts::PartRef,
) -> Option<be_lib_parts::WrittenContent> {
    C::of_stored_file(name, part).map(|content| content.written())
}

pub(crate) fn from_file<C: FileForm>(
    current: Option<&[u8]>,
    name: &str,
    bytes: Vec<u8>,
    client: u64,
) -> Option<Vec<u8>> {
    let current = match current {
        Some(current) => Some(C::decode(current).ok()?),
        None => None,
    };
    Some(C::from_file(current.as_ref(), name, bytes, client)?.encode())
}
