//! A document's frame drawn at another scale than it was laid out at, for one shown across
//! displays of different scales: laid out once, with its text drawn anew at each display's scale.

use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_types::NodeId;

use crate::context::Context;
use crate::display::{Display, Layer};
use crate::frame_output::WindowOutput;
use crate::painter::Shape;

/// The displays of the last frame, by where each is held, as they were laid out and as they are
/// at the scale: what a frame did not change is not drawn anew.
#[derive(Default)]
pub struct Rescaled {
    held: HashMap<*const Display, (Rc<Display>, Rc<Display>)>,
    factor: f32,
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
        let before = match std::mem::replace(&mut self.factor, factor) == factor {
            true => std::mem::take(&mut self.held),
            false => HashMap::default(),
        };
        let mut rescaling = Rescaling {
            before,
            held: HashMap::default(),
            factor,
            context,
        };
        let layers = rescaling.layers(&output.layers);
        self.held = rescaling.held;
        WindowOutput {
            layers: Rc::new(layers),
            pixels_per_point,
            ..output.clone()
        }
    }
}

struct Rescaling<'a> {
    before: HashMap<*const Display, (Rc<Display>, Rc<Display>)>,
    held: HashMap<*const Display, (Rc<Display>, Rc<Display>)>,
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
        let kept = self.held.get(&key).or_else(|| self.before.get(&key));
        if let Some((_, rescaled)) = kept {
            let rescaled = Rc::clone(rescaled);
            self.held
                .insert(key, (Rc::clone(display), Rc::clone(&rescaled)));
            return rescaled;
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
