//! What Space draws of its own beside the program's windows (a panel's chrome, the cursor, a
//! notice): each a small beui document, in the theme the program's own documents follow.

use beui_core::context::Context;
use beui_core::document::Document;
use beui_core::frame_output::WindowOutput;
use beui_types::{Pos2, PreferenceLayers, Rect, Vec2, WindowId};
use beui_view::native_api;
use beui_view::primitives::Root;
use beui_view::reactive::{NodeId, ReadSignal, Set, Signal, component, create_signal, view};
use beui_view::types::Color;

pub struct Sheet<P: 'static> {
    context: Context,
    document: Document,
    props: Signal<P>,
    /// What it was last drawn as.
    drawn: Option<(P, Vec2, f32, PreferenceLayers)>,
    version: u64,
    output: WindowOutput,
}

impl<P: Clone + PartialEq + 'static> Sheet<P> {
    /// A sheet shown as `window`, in the fonts and preferences of `beside`, its content built once
    /// from what it is told to show (`draw`).
    pub fn new(
        window: WindowId,
        beside: &Context,
        props: P,
        content: impl FnOnce(ReadSignal<P>) -> NodeId,
    ) -> Self {
        let context = beside.beside();
        let mut signal = None;
        let document = native_api::build(|| {
            let props = create_signal(props);
            signal = Some(props);
            view! {
                <Clear content={content(props.read_only())} />
            }
        });
        let mut output = context.run(|_| {}).windows.swap_remove(0);
        output.id = window;
        Self {
            context,
            document,
            props: signal.expect("the document was built"),
            drawn: None,
            version: 0,
            output,
        }
    }

    /// Draws `props` in `size` points; whether it looks different.
    pub fn draw(&mut self, props: P, size: Vec2, pixels_per_point: f32) -> bool {
        let drawn = (
            props,
            size,
            pixels_per_point,
            self.context.preferences().layers(),
        );
        if self.drawn.as_ref() == Some(&drawn) {
            return false;
        }
        beui_core::current::enter(&mut self.document, || self.props.set(drawn.0.clone()));
        self.drawn = Some(drawn);
        self.version += 1;
        self.context.set_pixels_per_point(pixels_per_point);
        let mut output = self.context.run(|context| {
            self.document
                .show(context, Rect::from_min_size(Pos2::ZERO, size));
        });
        self.output = WindowOutput {
            id: self.output.id,
            size,
            ..output.windows.swap_remove(0)
        };
        true
    }

    /// Another each time it looks different.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn output(&self) -> &WindowOutput {
        &self.output
    }
}

#[component]
fn Clear(content: NodeId) -> Root {
    view! {
        <Root clear_color=Color::TRANSPARENT>{content}</Root>
    }
}
