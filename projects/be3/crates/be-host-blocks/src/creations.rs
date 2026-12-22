//! Making a block from an app's template (`ChildContent::Creation`): the templates the apps
//! staged offer, and how a creation's editor is asked to make its block once its placer commits
//! it, as the stack's instance steps one.

use std::sync::Arc;

use be_sdk_api::{CreationProgress, EditorInstanceId, shell_types::ChildCreation};
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use crate::forwarded::Forwarded;
use crate::serving::ServingHost;

/// A template of an app's editor: the editor, the template's id, whether its options show as a
/// dialog its placer accepts, and its name.
#[derive(Clone, Debug)]
pub struct CreationTarget {
    pub editor: Uuid,
    pub template: Arc<str>,
    pub dialog: bool,
    pub name: Arc<str>,
}

/// The templates the editors of a set of apps offer, each with its app.
#[derive(Default)]
pub struct Templates(Vec<(Arc<AppManifest>, CreationTarget)>);

impl Templates {
    /// Those `manifests` offer. Their ids and names live as long as the process, as a role
    /// names its template (`InstanceRole::Creation`): made again only when the apps staged are
    /// others.
    pub fn of(manifests: &[Arc<AppManifest>]) -> Self {
        let mut templates = Vec::new();
        for app in manifests {
            for editor in &app.editors {
                for template in &editor.templates {
                    templates.push((
                        Arc::clone(app),
                        CreationTarget {
                            editor: Uuid::from_bytes(editor.id),
                            template: Arc::from(template.id.as_str()),
                            dialog: template.dialog,
                            name: Arc::from(template.name.as_str()),
                        },
                    ));
                }
            }
        }
        Self(templates)
    }

    pub fn iter(&self) -> impl Iterator<Item = &(Arc<AppManifest>, CreationTarget)> {
        self.0.iter()
    }

    /// The app and template `editor` makes blocks from as `template`.
    pub fn find(&self, editor: Uuid, template: &str) -> Option<(Arc<AppManifest>, CreationTarget)> {
        self.0
            .iter()
            .find(|(_, target)| target.editor == editor && &*target.template == template)
            .map(|(app, target)| (Arc::clone(app), target.clone()))
    }
}

/// What a creation that could not make its block says.
pub fn creation_failed(name: &str, error: &str) -> String {
    format!("{name} could not be created: {error}")
}

/// Steps a creation named `name` one frame: until its placer commits it (`commit`), it shows its
/// options; then `create` makes the block (answering none while it waits on its editor), which
/// goes where the commit put it, named as it said; one that fails is failed until committed
/// again. Answers whether its progress changed, which its placer's status says.
pub fn step_creation(
    name: &str,
    commit: &mut Option<ChildCreation>,
    progress: &mut Option<CreationProgress>,
    create: impl FnOnce() -> Result<Option<Uuid>, String>,
) -> bool {
    let next = match commit.as_ref() {
        _ if matches!(progress, Some(CreationProgress::Created(_))) => return false,
        None if matches!(progress, Some(CreationProgress::Failed(_))) => return false,
        None => CreationProgress::Options,
        Some(held) => match be_host_stack::app_graph::parent_of(held.parent) {
            None => {
                *commit = None;
                CreationProgress::Failed("Your files are still loading".to_owned())
            }
            Some(parent) => {
                let named = held.name.clone();
                match create() {
                    Ok(Some(block)) => {
                        be_host_stack::set_parent(block, parent);
                        if let Some(named) = named {
                            be_host_stack::name_when_created(block, named);
                        }
                        CreationProgress::Created(block.into_bytes())
                    }
                    Ok(None) => CreationProgress::Working,
                    Err(error) => {
                        *commit = None;
                        CreationProgress::Failed(creation_failed(name, &error))
                    }
                }
            }
        },
    };
    let changed = progress.as_ref() != Some(&next);
    *progress = Some(next);
    changed
}

/// A creation an editor the root embeds placed, run by its template's editor.
pub struct Creation {
    pub target: CreationTarget,
    /// The commit its placer sent (`commit-child`).
    pub commit: Option<ChildCreation>,
    /// Whether its editor was asked to make the block (`Forwarded::commit_creation`).
    committed: bool,
    pub progress: Option<CreationProgress>,
}

impl Creation {
    pub fn new(target: CreationTarget) -> Self {
        Self {
            target,
            commit: None,
            committed: false,
            progress: None,
        }
    }

    /// Steps it as `step_creation` does: once its editor `editor` in `forwarded` is open (and its
    /// dialog accepted), asks it to make the block, which it answers with `created` (the block it
    /// made, or why not). Answers whether its progress changed.
    pub fn step<H: ServingHost + Default>(
        &mut self,
        forwarded: &mut Forwarded<H>,
        editor: EditorInstanceId,
        created: Option<Result<Uuid, String>>,
    ) -> bool {
        let Self {
            target,
            commit,
            committed,
            progress,
        } = self;
        step_creation(&target.name, commit, progress, || {
            let ready = match target.dialog {
                true => forwarded.answer(editor) == Some(be_sdk_api::DialogAnswer::Accepted),
                false => forwarded.is_open(editor),
            };
            if !ready {
                return Ok(None);
            }
            if !*committed {
                *committed = true;
                forwarded.commit_creation(editor);
            }
            match created {
                None => Ok(None),
                Some(Ok(block)) => Ok(Some(block)),
                Some(Err(error)) => {
                    *committed = false;
                    Err(error)
                }
            }
        })
    }
}

/// How far a creation's block got, as its placer's status says it: failed once its editor could
/// not open or its app stopped (`error`), whatever it was asked, unless it had made the block;
/// else `creation`'s progress. `target` is the creation it is of while it runs no editor.
pub fn creation_status(
    creation: Option<&Creation>,
    error: Option<&String>,
    target: Option<&CreationTarget>,
) -> Option<CreationProgress> {
    let progress = creation.and_then(|creation| creation.progress.clone());
    let target = creation.map(|creation| &creation.target).or(target);
    match (error, target) {
        (Some(error), Some(target)) if !matches!(progress, Some(CreationProgress::Created(_))) => {
            Some(CreationProgress::Failed(creation_failed(
                &target.name,
                error,
            )))
        }
        _ => progress,
    }
}

#[cfg(test)]
mod tests;
