//! Flat groups use the same persistent component IDs as the transform map.
//! Membership belongs to the project, even when a member is absent from the view.
use super::{Canvas, Edits, Item};
use std::collections::{BTreeMap, BTreeSet};

impl Edits {
    pub(super) fn group_id(&self, id: &str) -> Option<u32> {
        self.0.get(id)?.group
    }

    fn counts(&self) -> BTreeMap<u32, usize> {
        let mut counts = BTreeMap::new();
        for group in self.0.values().filter_map(|a| a.group) {
            *counts.entry(group).or_default() += 1;
        }
        counts
    }

    pub(super) fn validate_groups(&self) -> Result<(), String> {
        if self.counts().iter().any(|(&id, &n)| id == 0 || n < 2) {
            return Err("Invalid HUD group".into());
        }
        Ok(())
    }

    /// Returns all persistent members (including id), or an empty list for
    /// individual items. The current paint order has no effect on membership.
    pub fn members(&self, id: &str) -> Vec<String> {
        let Some(group) = self.group_id(id) else {
            return Vec::new();
        };
        self.0
            .iter()
            .filter(|(_, a)| a.group == Some(group))
            .map(|(key, _)| key.clone())
            .collect()
    }

    /// Group visible, unlocked members of this view, without changing their
    /// positions, flags, or order. Regrouping can leave older groups smaller.
    pub fn group(&mut self, items: &[Item], selected: &[String]) -> bool {
        let selected: BTreeSet<_> = selected.iter().map(String::as_str).collect();
        let ids: BTreeSet<_> = items
            .iter()
            .filter(|i| selected.contains(i.id.as_str()) && self.available(i))
            .map(|i| i.id.as_str())
            .collect();
        if ids.len() < 2
            || ids.iter().any(|id| id.is_empty() || id.len() > 512)
            || self.0.len() + ids.iter().filter(|id| !self.0.contains_key(**id)).count() > 16384
        {
            return false;
        }
        let counts = self.counts();
        if let Some(old) = self.group_id(ids.first().unwrap())
            && counts[&old] == ids.len()
            && ids.iter().all(|id| self.group_id(id) == Some(old))
        {
            return false;
        }
        // The document has at most 16384 entries, so a free ID always exists.
        let group = (1..=16385).find(|id| !counts.contains_key(id)).unwrap();
        for id in ids {
            self.0.entry(id.to_owned()).or_default().group = Some(group);
        }
        let remaining = self.counts();
        self.clear_groups(|g| remaining[&g] < 2);
        true
    }

    pub fn ungroup(&mut self, selected: &[String]) -> bool {
        let groups: BTreeSet<_> = selected.iter().filter_map(|id| self.group_id(id)).collect();
        if groups.is_empty() {
            return false;
        }
        self.clear_groups(|g| groups.contains(&g));
        true
    }

    fn clear_groups(&mut self, remove: impl Fn(u32) -> bool) {
        self.0.retain(|_, a| {
            if a.group.is_some_and(&remove) {
                a.group = None;
            }
            a.edit.is_some() || a.group.is_some()
        });
    }

    fn available(&self, i: &Item) -> bool {
        let edit = self.get(&i.id, i.geometry);
        edit.visible && !edit.locked && i.edit.visible && !i.edit.locked
    }
}

impl Canvas {
    /// The inspector can still use select() to work on a single group member.
    pub fn select_item(&mut self, id: &str, toggle: bool, edits: &Edits, items: &[Item]) {
        let group = edits.group_id(id);
        let mut members = Vec::new();
        for item in items {
            if (item.id == id || (group.is_some() && edits.group_id(&item.id) == group))
                && edits.available(item)
            {
                members.push(item.id.as_str());
            }
        }
        if !members.contains(&id) {
            return;
        }
        if !toggle {
            self.selected.clear()
        }
        let remove = toggle && members.iter().all(|id| self.is_selected(id));
        if remove {
            self.selected.retain(|key| !members.contains(&key.as_str()));
        } else {
            for key in members {
                if !self.is_selected(key) {
                    self.selected.push(key.to_owned())
                }
            }
        }
    }
}
