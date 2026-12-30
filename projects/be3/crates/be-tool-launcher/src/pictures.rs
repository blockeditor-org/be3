use std::collections::VecDeque;
use std::io::{self, Cursor, Write};
use std::sync::{Arc, Mutex, PoisonError};

use image::{ImageDecoder as _, ImageReader, Limits};
use url::Url;

use crate::net::Http;
use crate::tasks::{Event, Tasks};

/// How many pictures are fetched and decoded at a time.
const AT_ONCE: usize = 2;
const MAX_BYTES: usize = 10_000_000;
/// The most pixels a picture may have: a screenshot of a 4K screen has 8 million.
const MAX_PIXELS: u64 = 16_000_000;
/// The largest a picture is shown at. A larger one is scaled down.
const SHOWN: (u32, u32) = (1200, 4096);
/// The most pixels that are held to be shown, at 4 bytes each.
pub(crate) const HELD_PIXELS: u64 = 32_000_000;
/// The most pictures that are asked for by one conversation, the faces beside its comments among
/// them.
pub(crate) const MAX_PICTURES: usize = 60;

pub(crate) struct Pixels {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

/// The address to load the picture at `url` from, if it is loaded. Anyone can comment on a pull request, so what a comment
/// names is loaded only from GitHub, which has what is attached to a comment and what is in the
/// repository.
pub(crate) fn githubs(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    let host = url.host_str()?;
    let githubs = match host {
        "github.com" => ["/user-attachments/", "/blockeditor-org/be3/"]
            .iter()
            .any(|start| url.path().starts_with(start)),
        _ => host.ends_with(".githubusercontent.com"),
    };
    let plain = url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    (githubs && plain).then(|| url.into())
}

/// The pictures that wait to be fetched.
#[derive(Clone, Default)]
pub(crate) struct Queue(Arc<Mutex<Waiting>>);

#[derive(Default)]
struct Waiting {
    urls: VecDeque<String>,
    fetching: usize,
}

impl Queue {
    pub(crate) fn push(&self, url: String, tasks: &Tasks) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.urls.push_back(url);
        if waiting.fetching == AT_ONCE {
            return;
        }
        waiting.fetching += 1;
        let (queue, tasks) = (self.clone(), tasks.clone());
        std::thread::spawn(move || {
            while let Some(url) = queue.next() {
                let pixels = fetch(tasks.http(), &url);
                tasks.send(Event::Image(url, pixels));
            }
        });
    }

    /// Lets go of those that were not begun.
    pub(crate) fn clear(&self) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.urls.clear();
    }

    fn next(&self) -> Option<String> {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let next = waiting.urls.pop_front();
        if next.is_none() {
            waiting.fetching -= 1;
        }
        next
    }
}

fn fetch(http: &dyn Http, url: &str) -> Result<Pixels, String> {
    let mut body = Bounded(Vec::new());
    let url = &githubs(url).ok_or("It is not loaded.")?;
    match http.send("GET", url, &[], &mut body)? {
        200 => decode(body.0),
        status => Err(format!("{url} answered {status}.")),
    }
}

struct Bounded(Vec<u8>);

impl Write for Bounded {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len() + bytes.len() > MAX_BYTES {
            return Err(io::Error::other("the picture is too large"));
        }
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn decode(bytes: Vec<u8>) -> Result<Pixels, String> {
    let told = |error: image::ImageError| error.to_string();
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(told)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err("The picture is empty.".to_owned());
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(format!("The picture is too large, {width} by {height}."));
    }
    let mut decoded = image::DynamicImage::from_decoder(decoder).map_err(told)?;
    if width > SHOWN.0 || height > SHOWN.1 {
        decoded = decoded.resize(SHOWN.0, SHOWN.1, image::imageops::FilterType::Triangle);
    }
    let rgba = decoded.into_rgba8();
    Ok(Pixels {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}
