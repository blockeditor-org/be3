use crate::placer::Placer;
use std::cell::RefCell;
use std::rc::Rc;

use uuid::Uuid;

use super::EditorCore;
use crate::{BlockParent, DialogAnswer, EditorHost};

type Maker = Rc<dyn Fn(&CreationCore) -> Result<Uuid, String>>;

/// The dialog a block is made with.
#[derive(Clone)]
pub struct CreationCore(Rc<Inner>);

struct Inner {
    editor: EditorCore,
    template: String,
    maker: RefCell<Option<Maker>>,
}

impl CreationCore {
    pub const MAIN: &str = "main";

    pub fn new(host: EditorHost, template: impl Into<String>) -> Self {
        Self(Rc::new(Inner {
            editor: EditorCore::new(host, Uuid::nil()),
            template: template.into(),
            maker: RefCell::new(None),
        }))
    }

    /// The dialog's editor, which has no block of its own.
    pub fn editor(&self) -> &EditorCore {
        &self.0.editor
    }

    pub fn template(&self) -> &str {
        &self.0.template
    }

    pub fn create<C: be_block_content::BlockContent>(&self, content: &C) -> Uuid {
        self.0.editor.graph().create(content, BlockParent::Detached)
    }

    pub fn accept(&self) {
        Placer::of(self.0.editor.host().clone()).close(DialogAnswer::Accepted);
    }

    pub fn cancel(&self) {
        Placer::of(self.0.editor.host().clone()).close(DialogAnswer::Dismissed);
    }

    /// Makes the block once the host asks for it, as `make`, which takes the place of any given
    /// before. It is kept for as long as this is, so it holds none of it.
    pub fn on_create(&self, make: impl Fn(&Self) -> Result<Uuid, String> + 'static) {
        *self.0.maker.borrow_mut() = Some(Rc::new(make));
    }

    pub fn create_block(&self) -> Result<Uuid, String> {
        let maker = self.0.maker.borrow().clone();
        match maker {
            Some(make) => make(self),
            None => Err("this editor does not create blocks".to_owned()),
        }
    }
}
