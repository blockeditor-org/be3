//! gRPC framing and just enough of protocol buffers to read and write the fields the relay looks at.

use bytes::{BufMut, Bytes, BytesMut};

/// A digest as the relay keys it: "hash/size".
pub type BlobKey = String;

pub fn digest_key(hash: &str, size: u64) -> BlobKey {
    format!("{hash}/{size}")
}

pub const CODE_NOT_FOUND: u32 = 5;
pub const CODE_FAILED_PRECONDITION: u32 = 9;
pub const CODE_UNIMPLEMENTED: u32 = 12;
pub const CODE_INTERNAL: u32 = 13;
pub const CODE_UNAVAILABLE: u32 = 14;

/// gRPC framing: a flag byte (0, not compressed), the length in four bytes, the message.
pub fn frame(message: &[u8]) -> Bytes {
    let mut out = BytesMut::with_capacity(5 + message.len());
    out.put_u8(0);
    out.put_u32(message.len() as u32);
    out.put_slice(message);
    out.freeze()
}

/// The messages of a request body; `Ok(None)` for a compressed one, which the relay leaves alone.
pub fn split_messages(mut body: &[u8]) -> Result<Option<Vec<&[u8]>>, String> {
    let mut messages = Vec::new();
    while !body.is_empty() {
        if body.len() < 5 {
            return Err("a cut message".to_owned());
        }
        if body[0] != 0 {
            return Ok(None);
        }
        let length = u32::from_be_bytes([body[1], body[2], body[3], body[4]]) as usize;
        if body.len() < 5 + length {
            return Err("a cut message".to_owned());
        }
        messages.push(&body[5..5 + length]);
        body = &body[5 + length..];
    }
    Ok(Some(messages))
}

/// A framed message's bytes, unzipped when its flag says it is compressed (with gzip, the only encoding asked for).
pub fn decompress(framed: &[u8]) -> Result<Vec<u8>, String> {
    if framed[0] == 0 {
        return Ok(framed[5..].to_vec());
    }
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&framed[5..]), &mut out)
        .map_err(|error| error.to_string())?;
    Ok(out)
}

pub fn read_varint(bytes: &[u8]) -> Result<(u64, usize), String> {
    let mut value = 0u64;
    for (index, &byte) in bytes.iter().enumerate().take(10) {
        value |= u64::from(byte & 0x7f) << (7 * index);
        if byte < 0x80 {
            return Ok((value, index + 1));
        }
    }
    Err("a bad varint".to_owned())
}

pub fn append_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub fn append_bytes_field(out: &mut Vec<u8>, number: u32, value: &[u8]) {
    append_varint(out, u64::from(number) << 3 | 2);
    append_varint(out, value.len() as u64);
    out.extend_from_slice(value);
}

pub fn append_varint_field(out: &mut Vec<u8>, number: u32, value: u64) {
    append_varint(out, u64::from(number) << 3);
    append_varint(out, value);
}

/// One field of a message: its number, wire type, raw bytes (key included), and value (the bytes of a
/// length-delimited field, or the number of a varint).
pub struct Field<'a> {
    pub number: u32,
    pub wire_type: u8,
    pub raw: &'a [u8],
    pub value: &'a [u8],
    pub varint: u64,
}

pub fn fields(message: &[u8]) -> Result<Vec<Field<'_>>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < message.len() {
        let start = at;
        let (key, n) = read_varint(&message[at..])?;
        at += n;
        let number = (key >> 3) as u32;
        let wire_type = (key & 7) as u8;
        let mut value: &[u8] = &[];
        let mut varint = 0;
        match wire_type {
            0 => {
                let (v, n) = read_varint(&message[at..])?;
                varint = v;
                at += n;
            }
            1 => at += 8,
            2 => {
                let (length, n) = read_varint(&message[at..])?;
                at += n;
                if ((message.len() - at) as u64) < length {
                    return Err("a cut field".to_owned());
                }
                value = &message[at..at + length as usize];
                at += length as usize;
            }
            5 => at += 4,
            other => return Err(format!("wire type {other}")),
        }
        if at > message.len() {
            return Err("a cut field".to_owned());
        }
        out.push(Field {
            number,
            wire_type,
            raw: &message[start..at],
            value,
            varint,
        });
    }
    Ok(out)
}

/// A message's repeated length-delimited field `number`, apart from its other fields, kept as they were.
pub fn split_repeated(message: &[u8], number: u32) -> Result<(Vec<u8>, Vec<&[u8]>), String> {
    let mut rest = Vec::new();
    let mut values = Vec::new();
    for field in fields(message)? {
        if field.number == number && field.wire_type == 2 {
            values.push(field.value);
        } else {
            rest.extend_from_slice(field.raw);
        }
    }
    Ok((rest, values))
}

pub fn first_bytes_field(message: &[u8], number: u32) -> Result<&[u8], String> {
    fields(message)?
        .into_iter()
        .find(|field| field.number == number && field.wire_type == 2)
        .map(|field| field.value)
        .ok_or_else(|| format!("no field {number}"))
}

/// The last varint field `number`, 0 when there is none.
pub fn varint_field(message: &[u8], number: u32) -> Result<u64, String> {
    Ok(fields(message)?
        .into_iter()
        .rev()
        .find(|field| field.number == number && field.wire_type == 0)
        .map_or(0, |field| field.varint))
}

/// A Digest: hash (1) and size_bytes (2).
pub fn parse_digest(digest: &[u8]) -> Result<BlobKey, String> {
    let hash = first_bytes_field(digest, 1)?;
    let size = varint_field(digest, 2)?;
    Ok(digest_key(&String::from_utf8_lossy(hash), size))
}

/// The blob a ByteStream resource name names: [INSTANCE/]uploads/UUID/blobs/HASH/SIZE[/...] for a Write,
/// [INSTANCE/]blobs/HASH/SIZE for a Read, or compressed-blobs/COMPRESSOR/HASH/SIZE in place of blobs/HASH/SIZE.
pub fn resource_key(name: &str) -> Result<(BlobKey, bool), String> {
    let parts: Vec<&str> = name.split('/').collect();
    for (index, part) in parts.iter().enumerate() {
        let hash_at = match *part {
            "blobs" => index + 1,
            "compressed-blobs" => index + 2,
            _ => continue,
        };
        if hash_at + 1 < parts.len() {
            let size: u64 = parts[hash_at + 1]
                .parse()
                .map_err(|_| format!("a resource name with a bad size: {name:?}"))?;
            return Ok((
                digest_key(parts[hash_at], size),
                *part == "compressed-blobs",
            ));
        }
    }
    Err(format!("a resource name without a blob: {name:?}"))
}

/// The last part of a call's path, its method.
pub fn short_path(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn code_name(code: u32) -> String {
    match code {
        CODE_NOT_FOUND => "NOT_FOUND".to_owned(),
        CODE_FAILED_PRECONDITION => "FAILED_PRECONDITION".to_owned(),
        _ => format!("status {code}"),
    }
}

/// A grpc-message as the header carries it: percent-encoded outside printable ASCII.
pub fn encode_message(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    for byte in message.bytes() {
        if (0x20..0x7f).contains(&byte) && byte != b'%' {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
