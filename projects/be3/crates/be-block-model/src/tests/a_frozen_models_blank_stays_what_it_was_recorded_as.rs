use be_wasm_schema::{Schema, frozen::verdict};

use super::*;

/// Two builds of a type whose `Default` is written by hand: `$width` is all they differ in.
macro_rules! build {
    ($build:ident, $width:literal) => {
        mod $build {
            use super::*;

            #[derive(Clone, Debug, PartialEq, Schema)]
            #[schema(unfrozen, closed)]
            pub enum Indentation {
                Tabs,
                Spaces { width: u8 },
            }

            impl Default for Indentation {
                fn default() -> Self {
                    Self::Spaces { width: $width }
                }
            }

            #[derive(Clone, Debug, Default, Model, PartialEq)]
            #[schema(unfrozen)]
            pub struct Page {
                pub indentation: Indentation,
                pub drafted: Latest<Indentation>,
                pub title: String,
            }
        }
    };
}

build!(recorded, 2);
build!(changed, 4);

/// A blank field is not saved, so a build that reads it as something else changes every document
/// that never set it, which none of its bytes would tell.
#[test]
fn a_frozen_models_blank_stays_what_it_was_recorded_as() {
    let asked = verdict::<recorded::Page>(None).expect_err("it has no record");
    let (_, record) = asked.split_once("\n\n").expect("it prints one");
    assert_eq!(verdict::<recorded::Page>(Some(record)), Ok(()));

    let refused = verdict::<changed::Page>(Some(record)).expect_err("its blanks changed");
    for field in ["indentation", "drafted"] {
        let told = format!("Page.{field}'s default is what an older build reads");
        assert!(refused.contains(&told), "{field}: {refused}");
    }
    assert!(!refused.contains("Page.title"), "{refused}");
}
