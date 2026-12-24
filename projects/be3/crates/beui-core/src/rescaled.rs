//! A document's frame drawn at another scale than it was laid out at, for one shown across
//! displays of different scales: laid out once, with its text drawn anew at each display's scale.

use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_types::NodeId;

use crate::context::Context;
use crate::display::{Display, Layer};
use crate::frame_output::WindowOutput;
use crate::painter::Shape;

/// The displays drawn, by where each is held, as they were laid out and as they are at the scale:
/// what a frame did not change is not drawn anew, whatever holds it.
#[derive(Default)]
pub struct Rescaled {
    held: HashMap<*const Display, (Rc<Display>, Rc<Display>)>,
    factor: f32,
    /// How many were left when those gone were last let go of.
    kept: usize,
}

impl Rescaled {
    /// `output` at `pixels_per_point`.
    pub fn output(
        &mut self,
        output: &WindowOutput,
        pixels_per_point: f32,
        context: &Context,
    ) -> WindowOutput {
        let factor = pixels_per_point / output.pixels_per_point;
        if factor == 1.0 {
            return output.clone();
        }
        if std::mem::replace(&mut self.factor, factor) != factor {
            self.held.clear();
        }
        let mut rescaling = Rescaling {
            held: &mut self.held,
            factor,
            context,
        };
        let layers = rescaling.layers(&output.layers);
        self.let_go();
        WindowOutput {
            layers: Rc::new(layers),
            pixels_per_point,
            ..output.clone()
        }
    }

    /// Lets go of the displays nothing else holds, once those may be half of all.
    fn let_go(&mut self) {
        if self.held.len() <= 2 * self.kept {
            return;
        }
        // One let go of lets go of what it holds in turn.
        loop {
            self.kept = self.held.len();
            self.held
                .retain(|_, (display, _)| Rc::strong_count(display) > 1);
            if self.held.len() == self.kept {
                break;
            }
        }
    }
}

struct Rescaling<'a> {
    held: &'a mut HashMap<*const Display, (Rc<Display>, Rc<Display>)>,
    factor: f32,
    context: &'a Context,
}

impl Rescaling<'_> {
    fn layers(&mut self, layers: &[Layer]) -> Vec<Layer> {
        let layers = layers.iter().map(|layer| match layer {
            Layer::Shape(shape) => Layer::Shape(self.shape(shape)),
            Layer::Display(at, display) => Layer::Display(*at, self.display(display)),
            Layer::Group(group, inner) => Layer::Group(*group, self.layers(inner).into()),
        });
        layers.collect()
    }

    fn display(&mut self, display: &Rc<Display>) -> Rc<Display> {
        let key = Rc::as_ptr(display);
        if let Some((_, rescaled)) = self.held.get(&key) {
            return Rc::clone(rescaled);
        }
        let children = display.children().into_iter();
        let children: HashMap<NodeId, Rc<Display>> = children
            .map(|(id, _, child)| (id, self.display(child)))
            .collect();
        let shapes = display.shapes.iter().map(|shape| self.shape(shape));
        let shapes = shapes.collect();
        let rescaled = Rc::new(display.redrawn(shapes, &|id| children.get(&id).cloned()));
        self.held
            .insert(key, (Rc::clone(display), Rc::clone(&rescaled)));
        rescaled
    }

    fn shape(&self, shape: &Shape) -> Shape {
        let mut shape = shape.clone();
        if let Shape::Text { galley, .. } = &mut shape {
            *galley = self.context.rastered(galley, self.factor);
        }
        shape
    }
}
