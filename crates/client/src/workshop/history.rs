//! Both inspectors share one chronological undo stack. A snapshot holds only
//! typed edits and the small recipe. No textures, pixels or copies of a skin.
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
        if let (Some(recipe), Some(editor)) = (&self.recipe, &mut p.editor)
            && editor.recipe() != *recipe
        {
            editor.restore(recipe)?;
        }
        *p.sources = self.sources.clone();
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    drag_start: Option<Snapshot>,
}
impl History {
    pub(super) fn record(&mut self, before: Snapshot, after: &Snapshot, held: bool) {
        if held {
            if &before != after && self.drag_start.is_none() {
                self.drag_start = Some(before);
            }
            return;
        }
        let start = self.drag_start.take().unwrap_or(before);
        if &start == after {
            return;
        }
        if self.undo.len() >= 50 {
            self.undo.remove(0);
        }
        self.undo.push(start);
        self.redo.clear();
    }
}

impl Panel {
    pub(super) fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }
    pub(super) fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    pub(super) fn restore(&mut self, p: &mut Project<'_>, redo: bool) -> bool {
        let history = &mut self.history;
        if history.drag_start.is_some() {
            return false;
        }
        let (from, to) = if redo {
            (&mut history.redo, &mut history.undo)
        } else {
            (&mut history.undo, &mut history.redo)
        };
        let Some(snapshot) = from.last() else {
            return false;
        };
        let now = Snapshot::take(p);
        if let Err(e) = snapshot.apply(p) {
            self.message = e;
            return false;
        }
        from.pop();
        to.push(now);
        self.message.clear();
        self.changed();
        self.select_group(
            self.selected.min(
                p.editor
                    .as_ref()
                    .map_or(0, |e| e.groups().len().saturating_sub(1)),
            ),
        );
        true
    }
}
