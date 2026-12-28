const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

pub fn extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => extension.to_ascii_lowercase(),
        _ => String::new(),
    }
}

const MEDIA_TYPES: [(&str, &str); 22] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("tiff", "image/tiff"),
    ("tif", "image/tiff"),
    ("ico", "image/x-icon"),
    ("pnm", "image/x-portable-anymap"),
    ("tga", "image/x-tga"),
    ("mp3", "audio/mpeg"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("m4a", "audio/mp4"),
    ("flac", "audio/flac"),
    ("pdf", "application/pdf"),
    ("zip", "application/zip"),
    ("ttf", "font/ttf"),
    ("wasm", "application/wasm"),
    ("epub", "application/epub+zip"),
];

pub fn media_type_of(name: &str) -> &'static str {
    let extension = extension(name);
    MEDIA_TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map_or("application/octet-stream", |(_, media_type)| media_type)
}

pub fn extension_of(media_type: &str) -> &'static str {
    match media_type {
        "audio/x-wav" => "wav",
        media_type => MEDIA_TYPES
            .iter()
            .find(|(_, known)| *known == media_type)
            .map_or("", |(extension, _)| extension),
    }
}

/// The longest name a file is offered under, in bytes, and the longest extension kept whole of one
/// cut to that.
const LONGEST_NAME: usize = 200;
const LONGEST_EXTENSION: usize = 32;

pub fn export_name(name: &str, extension: &str) -> String {
    let unsafe_in_names =
        |character: char| character.is_control() || FORBIDDEN.contains(&character);
    let safe = |text: &str| text.replace(unsafe_in_names, "-");
    let (stem, extension) = (safe(name.trim()), safe(extension));
    let stem = match stem.is_empty() {
        true => "Untitled".to_owned(),
        false => stem,
    };
    let name = match extension.is_empty() || self::extension(&stem) == extension {
        true => stem,
        false => format!("{stem}.{extension}"),
    };
    if name.len() <= LONGEST_NAME {
        return name;
    }
    let end = (name.rfind('.'))
        .filter(|dot| name.len() - dot <= LONGEST_EXTENSION)
        .map_or("", |dot| &name[dot..]);
    let cut = name.floor_char_boundary(LONGEST_NAME - end.len());
    format!("{}{end}", &name[..cut])
}
