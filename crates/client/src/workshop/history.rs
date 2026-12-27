//! What one undo brings back: the typed edits and the small recipe, never
//! textures or a copy of the skin.
use super::*;

#[derive(Clone, PartialEq)]
pub(super) struct Snapshot {
    pub(super) sources: Sources,
    pub(super) recipe: Option<String>,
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
