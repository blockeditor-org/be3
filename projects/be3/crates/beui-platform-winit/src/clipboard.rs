use be_lib_ui_types::ClipItem;
#[cfg(not(target_os = "ios"))]
use be_lib_ui_types::clipboard::formats;
use be_lib_window_system::clip::{Clip, HeldClip};
use be_lib_window_system::clipboard::PasteAnswer;
#[cfg(not(target_os = "ios"))]
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};

#[cfg(all(
    unix,
    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
))]
mod x11;

#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
use windows as system;

/// The system clipboard. A copy puts its plain text and its PNG there
/// together: on X11 (and Wayland, through XWayland) by owning the selection
/// itself (`x11`); on Windows and macOS through arboard, with what it does not
/// write added beside (`beside`); elsewhere through arboard, which carries
/// one of them. Pastes from other programs read through arboard.
/// The clip a copy wrote stays held, so pastes in this program get its other
/// representations until another program copies: on Windows the clipboard's
/// sequence number says so and on macOS the pasteboard's change count, and
/// be3 formats go there too, as their `stored` bytes; elsewhere the text on
/// the clipboard is compared with the text written.
/// Text goes there with `\r\n` line breaks on Windows and comes back with `\n`
/// (`text_with_crlf`, `text_from_system`).
#[derive(Default)]
pub struct Clipboard {
    #[cfg(not(target_os = "ios"))]
    inner: Option<arboard::Clipboard>,
    #[cfg(all(
        unix,
        not(any(target_os = "android", target_os = "macos", target_os = "ios"))
    ))]
    x11: Option<x11::Owner>,
    held: HeldClip,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    sequence: Option<i64>,
}

impl Clipboard {
    pub fn new() -> Self {
        Self {
            #[cfg(not(target_os = "ios"))]
            inner: arboard::Clipboard::new().ok(),
            #[cfg(all(
                unix,
                not(any(target_os = "android", target_os = "macos", target_os = "ios"))
            ))]
            x11: x11::Owner::connect(None),
            ..Self::default()
        }
    }

    pub fn copy(&mut self, clip: Clip) {
        #[cfg(not(target_os = "ios"))]
        self.write(&clip);
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            self.sequence = system::write(&clip.ready_items(), clip.plain_text().is_some())
                .or_else(system::sequence);
        }
        self.held.copy(clip);
    }

    pub fn paste(&mut self, wanted: &[String], answer: PasteAnswer) {
        let ours = self.ours();
        if let Some(clip) = self.held.current(ours) {
            return clip.resolve(wanted, move |item| answer.send(item));
        }
        let offered = self.offered_be3(wanted);
        answer.send(
            wanted
                .iter()
                .find_map(|format| self.read(format, offered.as_deref())),
        );
    }

    fn ours(&mut self) -> bool {
        if !self.held.holds() {
            return false;
        }
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            system::sequence() == self.sequence
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let now = self.text();
            self.held.wrote(now.as_deref())
        }
    }

    #[cfg(not(target_os = "ios"))]
    fn write(&mut self, clip: &Clip) {
        #[cfg(all(
            unix,
            not(any(target_os = "android", target_os = "macos", target_os = "ios"))
        ))]
        if let Some(owner) = &self.x11 {
            return owner.offer(&clip.ready_items());
        }
        let Some(clipboard) = &mut self.inner else {
            return;
        };
        if let Some(text) = clip.plain_text() {
            #[cfg(target_os = "windows")]
            let text = be_lib_window_system::clip::text_with_crlf(&text);
            let set = clipboard.set();
            #[cfg(target_os = "windows")]
            let set = match clip.is_secret() {
                true => arboard::SetExtWindows::exclude_from_monitoring(set),
                false => set,
            };
            #[cfg(target_os = "macos")]
            let set = match clip.is_secret() {
                true => arboard::SetExtApple::exclude_from_history(set),
                false => set,
            };
            let _ = set.text(text);
        } else if let Some(png) = clip.ready(formats::PNG) {
            set_image(clipboard, png);
        } else {
            let _ = clipboard.clear();
        }
    }

    /// On X11, the targets the selection's owner offers, asked once a paste
    /// and only when it wants a be3 format, so each be3 format read is one
    /// the owner has.
    fn offered_be3(&self, wanted: &[String]) -> Option<Vec<String>> {
        #[cfg(all(
            unix,
            not(any(target_os = "android", target_os = "macos", target_os = "ios"))
        ))]
        if wanted.iter().any(|format| formats::is_be3(format)) {
            return Some(self.x11.as_ref()?.targets());
        }
        let _ = wanted;
        None
    }

    fn read(&mut self, format: &str, offered: Option<&[String]>) -> Option<ClipItem> {
        let _ = offered;
        #[cfg(not(target_os = "ios"))]
        {
            match format {
                formats::TEXT => self.text().map(ClipItem::text),
                formats::PNG => self.image().map(ClipItem::png),
                #[cfg(any(target_os = "windows", target_os = "macos"))]
                format if formats::is_be3(format) => system::read(format),
                #[cfg(all(
                    unix,
                    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
                ))]
                format
                    if formats::is_be3(format)
                        && offered
                            .is_some_and(|offered| offered.iter().any(|held| held == format)) =>
                {
                    self.x11.as_ref()?.read(format)
                }
                _ => None,
            }
        }
        #[cfg(target_os = "ios")]
        {
            let _ = format;
            None
        }
    }

    fn text(&mut self) -> Option<String> {
        #[cfg(not(target_os = "ios"))]
        {
            self.inner
                .as_mut()?
                .get_text()
                .ok()
                .filter(|text| !text.is_empty())
                .map(be_lib_window_system::clip::text_from_system)
        }
        #[cfg(target_os = "ios")]
        {
            None
        }
    }

    #[cfg(not(target_os = "ios"))]
    fn image(&mut self) -> Option<Vec<u8>> {
        let image = match self.inner.as_mut()?.get_image() {
            Ok(image) => image,
            Err(arboard::Error::ContentNotAvailable) => return None,
            Err(error) => {
                eprintln!("beui: could not read the clipboard's image: {error}");
                return None;
            }
        };
        let mut data = Vec::new();
        if let Err(error) = PngEncoder::new(&mut data).write_image(
            image.bytes.as_ref(),
            image.width as u32,
            image.height as u32,
            ExtendedColorType::Rgba8,
        ) {
            eprintln!("beui: could not encode the clipboard's image: {error}");
            return None;
        }
        Some(data)
    }
}

#[cfg(not(target_os = "ios"))]
fn set_image(clipboard: &mut arboard::Clipboard, png: &[u8]) {
    let image = match image::load_from_memory_with_format(png, image::ImageFormat::Png) {
        Ok(image) => image.into_rgba8(),
        Err(error) => {
            eprintln!("beui: could not decode an image to copy: {error}");
            return;
        }
    };
    let (width, height) = image.dimensions();
    if let Err(error) = clipboard.set_image(arboard::ImageData {
        width: width as usize,
        height: height as usize,
        bytes: image.into_raw().into(),
    }) {
        eprintln!("beui: could not copy an image: {error}");
    }
}

/// be3 formats as registered clipboard formats, named by their format id and
/// holding their `stored` bytes, refs and all, so another be3 program reads
/// them; a PNG beside the text arboard wrote, as `CF_DIB` and the registered
/// `PNG` format other programs read; and the sequence number that changes with
/// every copy.
#[cfg(target_os = "windows")]
mod windows {
    use be_lib_ui_types::ClipItem;

    const CF_DIB: u32 = 8;

    pub(super) fn sequence() -> Option<i64> {
        clipboard_win::raw::seq_num().map(|sequence| i64::from(u32::from(sequence)))
    }

    /// Adds be3 formats and the PNG beside what arboard wrote. `None`: the
    /// clipboard's sequence number, read after, says whose the clipboard is.
    pub(super) fn write(items: &[ClipItem], text: bool) -> Option<i64> {
        let super::Beside { be3, png } = super::beside(items, text);
        if be3.is_empty() && png.is_none() {
            return None;
        }
        let Ok(_open) = clipboard_win::Clipboard::new_attempts(10) else {
            return None;
        };
        for item in be3 {
            if let Some(format) = clipboard_win::register_format(&item.format) {
                let _ = clipboard_win::raw::set_without_clear(format.get(), &item.stored());
            }
        }
        if let Some(png) = png {
            if let Some(format) = clipboard_win::register_format("PNG") {
                let _ = clipboard_win::raw::set_without_clear(format.get(), &png.data);
            }
            if let Some(dib) = super::dib(&png.data) {
                let _ = clipboard_win::raw::set_without_clear(CF_DIB, &dib);
            }
        }
        None
    }

    pub(super) fn read(format: &str) -> Option<ClipItem> {
        let id = clipboard_win::register_format(format)?.get();
        let _open = clipboard_win::Clipboard::new_attempts(10).ok()?;
        if !clipboard_win::raw::is_format_avail(id) {
            return None;
        }
        let mut data = Vec::new();
        clipboard_win::raw::get_vec(id, &mut data).ok()?;
        ClipItem::from_stored(format, &data)
    }
}

/// What a copy adds beside what arboard wrote: its be3 formats, and its PNG
/// when arboard wrote the text instead of it (arboard writes one of the two).
#[cfg(any(target_os = "windows", target_os = "macos", test))]
struct Beside<'a> {
    be3: Vec<&'a ClipItem>,
    png: Option<&'a ClipItem>,
}

#[cfg(any(target_os = "windows", target_os = "macos", test))]
fn beside(items: &[ClipItem], text: bool) -> Beside<'_> {
    Beside {
        be3: items
            .iter()
            .filter(|item| formats::is_be3(&item.format))
            .collect(),
        png: items
            .iter()
            .find(|item| item.format == formats::PNG)
            .filter(|_| text),
    }
}

/// be3 formats as pasteboard types, each a reverse-DNS UTI made from its
/// format id (`pasteboard_type`), holding their `stored` bytes, and a PNG
/// beside the text arboard wrote as `public.png`; and the change count that
/// moves with every copy. Written without a Mac to run it on: only its
/// compiling is checked.
#[cfg(target_os = "macos")]
mod macos {
    use be_lib_ui_types::ClipItem;
    use objc2::rc::Retained;
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSArray, NSData, NSString};

    pub(super) fn sequence() -> Option<i64> {
        Some(NSPasteboard::generalPasteboard().changeCount() as i64)
    }

    /// Adds be3 formats and the PNG beside what arboard wrote; the change
    /// count that adding them left, or `None` when there was nothing to add.
    pub(super) fn write(items: &[ClipItem], text: bool) -> Option<i64> {
        let super::Beside { be3, png } = super::beside(items, text);
        let mut typed: Vec<(Retained<NSString>, Vec<u8>)> = be3
            .into_iter()
            .map(|item| {
                let kind = super::pasteboard_type(&item.format);
                (NSString::from_str(&kind), item.stored())
            })
            .collect();
        if let Some(png) = png {
            typed.push((NSString::from_str("public.png"), png.data.clone()));
        }
        if typed.is_empty() {
            return None;
        }
        let pasteboard = NSPasteboard::generalPasteboard();
        let types = typed.iter().map(|(kind, _)| &**kind).collect::<Vec<_>>();
        // unsafe(ffi)
        let count = unsafe { pasteboard.addTypes_owner(&NSArray::from_slice(&types), None) };
        for (kind, data) in &typed {
            pasteboard.setData_forType(Some(&NSData::with_bytes(data)), kind);
        }
        Some(count as i64)
    }

    pub(super) fn read(format: &str) -> Option<ClipItem> {
        let kind = NSString::from_str(&super::pasteboard_type(format));
        let data = NSPasteboard::generalPasteboard().dataForType(&kind)?;
        ClipItem::from_stored(format, &data.to_vec())
    }
}

/// The pasteboard type of a be3 format: a reverse-DNS UTI, as NSPasteboard
/// expects, from the format id: `be3/blocks` is `org.be3.clip.blocks`.
#[cfg(any(target_os = "macos", test))]
fn pasteboard_type(format: &str) -> String {
    let name = format.strip_prefix("be3/").unwrap_or(format);
    let name = name
        .chars()
        .map(
            |c| match c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                true => c,
                false => '-',
            },
        )
        .collect::<String>();
    format!("org.be3.clip.{name}")
}

/// A PNG as a device-independent bitmap: a `BITMAPINFOHEADER` and 32-bit BGRA
/// rows, bottom row first, as Windows' `CF_DIB` holds an image.
#[cfg(any(target_os = "windows", test))]
fn dib(png: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    let mut dib = Vec::with_capacity(40 + image.as_raw().len());
    dib.extend(40u32.to_le_bytes());
    dib.extend(i32::try_from(width).ok()?.to_le_bytes());
    dib.extend(i32::try_from(height).ok()?.to_le_bytes());
    dib.extend(1u16.to_le_bytes());
    dib.extend(32u16.to_le_bytes());
    dib.extend(0u32.to_le_bytes()); // BI_RGB
    dib.extend(u32::try_from(image.as_raw().len()).ok()?.to_le_bytes());
    dib.extend([0u8; 16]); // resolution and palette
    for row in image.rows().rev() {
        for pixel in row {
            let [red, green, blue, alpha] = pixel.0;
            dib.extend([blue, green, red, alpha]);
        }
    }
    Some(dib)
}

#[cfg(test)]
mod tests;
