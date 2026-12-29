use crate::placer::Placer;
use std::cell::RefCell;
use std::rc::Rc;

use be_block_content::BlockContent;
use be_sdk_api::BlockParent;
use uuid::Uuid;

use super::Editor;
use crate::DialogAnswer;

type Maker = Rc<dyn Fn(&Creation) -> Result<Uuid, String>>;

/// The dialog a block is made with.
#[derive(Clone)]
pub struct Creation(Rc<Inner>);

struct Inner {
    editor: Editor,
    template: String,
    maker: RefCell<Option<Maker>>,
}

impl Creation {
    pub const MAIN: &str = "main";

    pub(crate) fn new(editor: Editor, template: impl Into<String>) -> Self {
        Self(Rc::new(Inner {
            editor,
            template: template.into(),
            maker: RefCell::new(None),
        }))
    }

    /// The dialog's editor, which has no block of its own.
    pub fn editor(&self) -> Editor {
        self.0.editor
    }

    pub fn template(&self) -> &str {
        &self.0.template
    }

    /// Makes a block of `content`, nowhere yet: what a maker answers with (`on_create`).
    pub fn create<C: BlockContent>(&self, content: &C) -> Uuid {
        self.0.editor.create(content, BlockParent::Detached)
    }

    pub fn accept(&self) {
        Placer::of(self.0.editor).close(DialogAnswer::Accepted);
    }

    pub fn cancel(&self) {
        Placer::of(self.0.editor).close(DialogAnswer::Dismissed);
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
