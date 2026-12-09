use be_lib_stable_hash::HashSet;
use std::sync::{Arc, atomic::AtomicBool};

use wasm_bindgen::{JsCast, prelude::*};

use be_wasm_guest_host::{
    Channel, Presented, Received,
    web::{Pictures, WebGuest, get, message, set},
};

pub struct PresentedBitmap {
    pub surface: u32,
    pub bitmap: web_sys::ImageBitmap,
}

impl Presented for PresentedBitmap {
    fn surface(&self) -> u32 {
        self.surface
    }
}

impl Pictures for PresentedBitmap {
    fn read(report: &JsValue) -> Vec<Self> {
        js_sys::Array::from(&get(report, "pictures"))
            .iter()
            .filter_map(|picture| {
                Some(PresentedBitmap {
                    surface: get(&picture, "surface").as_f64()? as u32,
                    bitmap: get(&picture, "bitmap").dyn_into().ok()?,
                })
            })
            .collect()
    }
}

pub struct WorkerChannel {
    guest: WebGuest<PresentedBitmap>,
    exported: HashSet<u32>,
}

impl WorkerChannel {
    pub(super) fn start(url: &str, waiting: Arc<AtomicBool>) -> Result<Self, String> {
        let guest = WebGuest::start(
            url,
            "./app.js",
            None,
            Arc::new(be_host_base::host::wake),
            waiting,
        )?;
        Ok(Self {
            guest,
            exported: HashSet::default(),
        })
    }

    pub fn offer(&self, image: u64, bitmap: &web_sys::ImageBitmap) {
        let message = message("import");
        set(&message, "image", &(image as f64).into());
        set(&message, "bitmap", bitmap);
        self.guest.post(&message, None);
    }

    pub fn withdraw(&self, image: u64) {
        let message = message("unimport");
        set(&message, "image", &(image as f64).into());
        self.guest.post(&message, None);
    }

    pub fn export(&mut self, surfaces: HashSet<u32>) {
        if self.exported == surfaces {
            return;
        }
        let listed = js_sys::Array::new();
        for surface in &surfaces {
            listed.push(&(*surface).into());
        }
        self.exported = surfaces;
        let message = message("export");
        set(&message, "surfaces", &listed);
        self.guest.post(&message, None);
    }

}

impl Channel for WorkerChannel {
    type Presented = PresentedBitmap;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool {
        self.guest.step(frames)
    }

    fn take_woken(&mut self) -> bool {
        self.guest.take_woken()
    }

    fn receive(&mut self) -> Received<PresentedBitmap> {
        self.guest.receive()
    }
}
