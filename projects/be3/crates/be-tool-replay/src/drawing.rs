//! Whether a guest drew right: it is played twice on this machine's gpu, once as it draws, each
//! frame onto what its canvas holds, and once with every frame drawn whole, and where the two show
//! something else its drawing went wrong. So did it where a frame changed more than it said, which
//! its host does not show.

use std::{collections::BTreeMap, path::Path, time::Duration};

use be_host_recorder::{Drawn, Replay};
use be_lib_texture_readback::{Alpha, Pixels, read};

/// How far apart a channel may be: a gradient or an edge drawn again rounds otherwise.
const ALIKE: u8 = 2;
/// How many of the frames that differ are kept as pictures.
const KEPT: usize = 4;

/// Plays the guests `load` loads, one as it draws and one whole, up to `to`, says of each frame that
/// differs where to `say`, and keeps pictures of the first beside `at`. How many differ, of how many.
pub fn checked(
    load: impl Fn(Drawn) -> Result<Replay, String>,
    to: Option<Duration>,
    at: &Path,
    mut say: impl FnMut(&str),
) -> Result<(usize, usize), String> {
    let (device, queue) = gpu()?;
    let drawn = |whole| Drawn {
        device: device.clone(),
        queue: queue.clone(),
        whole,
    };
    let (mut as_drawn, mut whole) = (load(drawn(false))?, load(drawn(true))?);
    let (mut differ, mut frames, mut number) = (0, 0, 0);
    // What each surface showed when it was presented last, by its number there.
    let mut last: BTreeMap<u32, (u64, Pixels)> = BTreeMap::new();
    while !(as_drawn.next_at()?).is_none_or(|at| to.is_some_and(|to| at > to)) {
        let (Some(step), Some(other)) = (as_drawn.step()?, whole.step()?) else {
            break;
        };
        number += 1;
        if step.sent != other.sent {
            say(&format!("#{number} said something else as it drew whole"));
        }
        let (shown, others) = (as_drawn.take_presented(), whole.take_presented());
        if shown.len() != others.len() {
            return Err(format!(
                "step {number} presents other surfaces as it draws whole"
            ));
        }
        for (one, other) in shown.iter().zip(others) {
            frames += 1;
            let read = |texture: &wgpu::Texture| {
                read(&device, &queue, texture, Alpha::Kept)
                    .ok_or("a canvas's pixels cannot be read back")
            };
            let (held, right) = (read(&one.texture)?, read(&other.texture)?);
            let was = last.insert(one.surface, (one.serial, held.clone()));
            let unsaid = was
                .filter(|(serial, _)| one.previous == Some(*serial))
                .zip(one.changed.as_ref())
                .and_then(|((_, was), changed)| {
                    difference(&held, &was, one.size, |x, y| {
                        !changed.iter().any(|rect| {
                            (rect.x..rect.x + rect.width).contains(&x)
                                && (rect.y..rect.y + rect.height).contains(&y)
                        })
                    })
                })
                .map(|(picture, told)| (picture, format!("changed and not said so, {told}")));
            let wrong = difference(&held, &right, one.size, |_, _| true).or(unsaid);
            let Some((picture, told)) = wrong else {
                continue;
            };
            differ += 1;
            say(&format!(
                "{:9.3} s  #{number} surface {}: {told}",
                step.at.as_secs_f64(),
                one.surface
            ));
            if differ <= KEPT {
                for (name, pixels) in [("drawn", held), ("whole", right), ("differs", picture)] {
                    let path = at.with_added_extension(format!("{number}-{name}.png"));
                    save(pixels, &path)?;
                }
            }
        }
    }
    Ok((differ, frames))
}

/// Where `held` is not `right`, within `size` from their top left and where `looked` at: a picture
/// of it, white where they differ, and the rows and columns it spans. None where they are alike.
pub(crate) fn difference(
    held: &Pixels,
    right: &Pixels,
    size: (u32, u32),
    looked: impl Fn(u32, u32) -> bool,
) -> Option<(Pixels, String)> {
    let mut picture = Pixels {
        width: held.width,
        height: held.height,
        rgba: vec![0; held.rgba.len()],
    };
    let (mut count, mut most) = (0, 0);
    let (mut from, mut to) = ((u32::MAX, u32::MAX), (0, 0));
    // Either texture may be larger than what it shows, and not by as much.
    let across = size.0.min(held.width).min(right.width);
    let down = size.1.min(held.height).min(right.height);
    for (x, y) in (0..down).flat_map(|y| (0..across).map(move |x| (x, y))) {
        let at = |pixels: &Pixels| (y as usize * pixels.width as usize + x as usize) * 4;
        let one = &held.rgba[at(held)..][..4];
        let other = &right.rgba[at(right)..][..4];
        let apart = one
            .iter()
            .zip(other)
            .map(|(one, other)| one.abs_diff(*other));
        let apart = apart.max().unwrap_or_default();
        if apart <= ALIKE || !looked(x, y) {
            continue;
        }
        (count, most) = (count + 1, most.max(apart));
        from = (from.0.min(x), from.1.min(y));
        to = (to.0.max(x), to.1.max(y));
        let at = at(held);
        picture.rgba[at..at + 4].fill(255);
    }
    (count > 0).then(|| {
        let told = format!(
            "{count} pixels by up to {most}, columns {} to {}, rows {} to {}",
            from.0, to.0, from.1, to.1
        );
        (picture, told)
    })
}

fn save(pixels: Pixels, path: &Path) -> Result<(), String> {
    let image = image::RgbaImage::from_raw(pixels.width, pixels.height, pixels.rgba);
    image
        .ok_or("a picture has other pixels than its size")?
        .save(path)
        .map_err(|why| format!("{}: {why}", path.display()))
}

fn gpu() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::default();
    let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default());
    let adapter = pollster::block_on(adapter)
        .map_err(|why| format!("no graphics adapter is available: {why}"))?;
    let device = adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & wgpu::Features::all_webgpu_mask(),
        required_limits: adapter.limits(),
        ..Default::default()
    });
    pollster::block_on(device).map_err(|why| format!("the adapter gave no device: {why}"))
}
