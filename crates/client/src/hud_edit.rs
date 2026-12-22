//! HUD adjustments use logical units and remain separate from imported files.
//! The painter and editor share the same transform, including signed scales.
use crate::layout::HudKind;
use egui::{Pos2, Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod canvas;
mod groups;
pub use canvas::Canvas;
pub(crate) use canvas::snap_translation;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub position: [f32; 2],
    pub anchor: [f32; 2],
    pub origin: [f32; 2],
    pub scale: [f32; 2],
    pub rotation: f32,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    pub order: i32,
}
impl Default for Edit {
    fn default() -> Self {
        Self {
            position: [0.; 2],
            anchor: [0.5; 2],
            origin: [0.5; 2],
            scale: [1.; 2],
            rotation: 0.,
            opacity: 1.,
            visible: true,
            locked: false,
            order: 0,
        }
    }
}
impl Edit {
    fn valid(self) -> bool {
        self.anchor
            .into_iter()
            .chain(self.origin)
            .all(|v| matches!(v, 0. | 0.5 | 1.))
            && self.position.iter().all(|v| v.abs() <= 16384.)
            && self.scale.iter().all(|v| (0.01..=16.).contains(&v.abs()))
            && self.rotation.abs() <= 360.
            && (0. ..=1.).contains(&self.opacity)
            && self.order.unsigned_abs() <= 1_000_000
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    /// Screen rectangle before applying the item's editable transform.
    pub base: Rect,
    pub reference: Rect,
    pub unit: f32,
    pub initial: Edit,
    /// The reference already includes the health artwork displacement.
    pub follows_health: bool,
}

fn point(r: Rect, uv: [f32; 2]) -> Pos2 {
    r.min + r.size() * Vec2::from(uv)
}
fn rotate(v: Vec2, degrees: f32) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(cos * v.x - sin * v.y, sin * v.x + cos * v.y)
}

impl Geometry {
    pub fn new(base: Rect, reference: Rect, unit: f32) -> Self {
        let unit = unit.max(f32::EPSILON);
        Self {
            base,
            reference,
            unit,
            follows_health: false,
            initial: Edit {
                position: ((base.center() - reference.center()) / unit).into(),
                ..Edit::default()
            },
        }
    }
    pub fn pivot(self, edit: Edit) -> Pos2 {
        point(self.reference, edit.anchor) + Vec2::from(edit.position) * self.unit
    }
    fn position(self, anchor: [f32; 2], pivot: Pos2) -> [f32; 2] {
        ((pivot - point(self.reference, anchor)) / self.unit).into()
    }
    pub fn transform(self, edit: Edit, p: Pos2) -> Pos2 {
        self.pivot(edit)
            + rotate(
                (p - point(self.base, edit.origin)) * Vec2::from(edit.scale),
                edit.rotation,
            )
    }
    pub fn inverse(self, edit: Edit, p: Pos2) -> Pos2 {
        point(self.base, edit.origin)
            + rotate(p - self.pivot(edit), -edit.rotation) / Vec2::from(edit.scale)
    }
    pub fn bounds(self, edit: Edit) -> Rect {
        self.rect(edit, self.base)
    }
    fn rect(self, edit: Edit, r: Rect) -> Rect {
        let corners = [
            r.left_top(),
            r.right_top(),
            r.left_bottom(),
            r.right_bottom(),
        ];
        Rect::from_points(&corners.map(|p| self.transform(edit, p)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub kind: HudKind,
    pub geometry: Geometry,
    pub edit: Edit,
    /// Interactive regions in the untransformed coordinate system. A skin
    /// image may cover the whole screen with only a tiny interactive part.
    pub hit: Rect,
    pub secondary_hit: Option<Rect>,
}
impl Item {
    pub fn hit_center(&self) -> Pos2 {
        self.geometry.transform(self.edit, self.hit.center())
    }
    pub fn contains(&self, p: Pos2) -> bool {
        let local = self.geometry.inverse(self.edit, p);
        self.hit.contains(local) || self.secondary_hit.is_some_and(|r| r.contains(local))
    }
    pub fn bounds(&self) -> Rect {
        let first = self.geometry.rect(self.edit, self.hit);
        self.secondary_hit
            .map_or(first, |r| first.union(self.geometry.rect(self.edit, r)))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Edits(BTreeMap<String, Adjustment>);

/// Keep relative placement for family defaults, whose source position can
/// move with the viewport, digit widths or a bound piece of artwork.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Adjustment {
    /// Membership alone never freezes the initial geometry or layer flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edit: Option<Edit>,
    relative: bool,
    /// Position or visibility changes must not pin the family paint order.
    custom_order: bool,
    custom_scale: bool,
    custom_rotation: bool,
}

impl Edits {
    pub(crate) fn overrides_order(&self) -> bool {
        self.0.values().any(|a| a.custom_order)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.0.len() > 16384 {
            return Err("Too many HUD adjustments".into());
        }
        for (id, a) in &self.0 {
            if id.is_empty()
                || id.len() > 512
                || a.edit.is_some_and(|e| !e.valid())
                || (a.group.is_none() && a.edit.is_none())
            {
                return Err("Invalid HUD adjustment".into());
            }
        }
        self.validate_groups()
    }
    pub fn reset(&mut self, id: &str) -> bool {
        if let Some(group) = self.group_id(id) {
            let changed = self.0[id].edit.is_some();
            self.0.insert(
                id.to_owned(),
                Adjustment {
                    group: Some(group),
                    ..Default::default()
                },
            );
            changed
        } else {
            self.0.remove(id).is_some()
        }
    }
    pub fn get(&self, id: &str, geometry: Geometry) -> Edit {
        let Some(a) = self.0.get(id) else {
            return geometry.initial;
        };
        let Some(mut edit) = a.edit else {
            return geometry.initial;
        };
        if !a.custom_order {
            edit.order = geometry.initial.order;
        }
        if !a.custom_scale {
            edit.scale = geometry.initial.scale;
        }
        if !a.custom_rotation {
            edit.rotation = geometry.initial.rotation;
        }
        if a.relative {
            edit.position =
                (Vec2::from(edit.position) + Vec2::from(geometry.initial.position)).into();
        }
        edit
    }
    pub fn set(&mut self, item: &Item, mut edit: Edit) -> bool {
        let g = item.geometry;
        let old = self.get(&item.id, g);
        if old.locked
            && (edit
                != Edit {
                    visible: edit.visible,
                    locked: edit.locked,
                    ..old
                })
        {
            return false;
        }
        if old.anchor != edit.anchor || old.origin != edit.origin {
            let new_pivot = g.transform(old, point(g.base, edit.origin));
            edit.position = g.position(edit.anchor, new_pivot);
        }
        if edit == old {
            return false;
        }
        if edit == g.initial {
            return self.reset(&item.id);
        }
        if !edit.valid() || item.id.is_empty() || item.id.len() > 512 {
            return false;
        }
        let relative = edit.anchor == g.initial.anchor;
        if relative {
            edit.position = (Vec2::from(edit.position) - Vec2::from(g.initial.position)).into();
        }
        if !edit.valid() || (self.0.len() >= 16384 && !self.0.contains_key(&item.id)) {
            return false;
        }
        self.0.insert(
            item.id.clone(),
            Adjustment {
                group: self.group_id(&item.id),
                edit: Some(edit),
                relative,
                custom_order: edit.order != g.initial.order,
                custom_scale: edit.scale != g.initial.scale,
                custom_rotation: edit.rotation != g.initial.rotation,
            },
        );
        true
    }
}
