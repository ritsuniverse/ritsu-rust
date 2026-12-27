//! What one undo brings back: the typed edits and the small recipe, never
//! textures or a copy of the skin.
use super::*;

#[derive(Clone)]
pub(super) struct Snapshot {
    pub(super) sources: Sources,
    pub(super) recipe: Option<String>,
}
/// The scorebar may still be read: that is not a change.
impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        let known = self.recipe.is_some() && other.recipe.is_some();
        self.sources == other.sources && (!known || self.recipe == other.recipe)
    }
}
impl Snapshot {
    pub(super) fn take(p: &Project<'_>) -> Self {
        Self {
            sources: p.sources.clone(),
            recipe: p.editor.as_ref().map(|e| e.recipe()),
        }
    }
    pub(super) fn apply(&self, p: &mut Project<'_>) -> Result<(), String> {
        self.sources.edits.validate()?;
        self.sources.look.validate()?;
        if self.sources.play.as_ref().is_some_and(|own| !own.valid()) {
            return Err(ritsu_lang::tr("skin.bad_hud").into());
        }
        if let (Some(recipe), Some(editor)) = (&self.recipe, &mut p.editor)
            && editor.recipe() != *recipe
        {
            editor.restore(recipe)?;
        }
        *p.sources = self.sources.clone();
        Ok(())
    }
    /// Whether the skin has to be read again. Colours and sizes do without.
    pub(super) fn reads(&self, next: &Self) -> bool {
        let (a, b) = (&self.sources, &next.sources);
        a.components != b.components
            || a.sounds != b.sounds
            || a.layout != b.layout
            || a.prefer_skin != b.prefer_skin
            || a.retouches != b.retouches
            || a.progress_group != b.progress_group
    }
}
