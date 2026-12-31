//! What can be done with the selected beatmap.
use super::draw::slanted;
use crate::{chips::Chips, footer::Tile};
use egui::{Color32, Id, Rect, Ui, pos2, vec2};
use ritsu_framework::ui::{
    Panel, Region,
    colors::RAISED,
    drawing::{self, Drawing},
};
use ritsu_lang::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Module {
    Mods,
    Random,
    Queue,
    Collections,
    Options,
    Edit,
    /// In place of the others while the mods are chosen.
    Reset,
    Done,
}

impl Module {
    pub const ALL: [Self; 6] = [
        Self::Mods,
        Self::Random,
        Self::Queue,
        Self::Collections,
        Self::Options,
        Self::Edit,
    ];
    fn look(self) -> (&'static str, Drawing, u32) {
        match self {
            Self::Mods => (tr("select.mods"), drawing::MODS, 0xb2ff66),
            Self::Random => (tr("select.random"), drawing::SHUFFLE, 0x66ccff),
            Self::Queue => (tr("select.queue"), drawing::QUEUE, 0xffd966),
            Self::Collections => (tr("select.collections"), drawing::BOOK, 0xff9966),
            Self::Options => (tr("select.options"), drawing::GEAR, 0x8c66ff),
            Self::Edit => (tr("select.edit"), drawing::WINDOW, 0xcdb0fb),
            Self::Reset => (tr("mods.reset"), drawing::UNDO, 0xff6666),
            Self::Done => (tr("mods.done"), drawing::CHECK, 0xb2ff66),
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Mods => tr("select.mods_tip"),
            Self::Collections => tr("select.collections_tip"),
            Self::Edit => tr("select.edit_tip"),
            Self::Random => tr("select.random_tip"),
            Self::Reset => tr("mods.reset_mods"),
            _ => "",
        }
    }
    /// Left and right click, for this frame.
    pub fn show(
        self,
        ui: &Ui,
        area: Rect,
        u: f32,
        key: &str,
        [badge, asked]: [usize; 2],
        enabled: bool,
    ) -> (bool, bool) {
        let (name, icon, hex) = self.look();
        let color = Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        Tile {
            hint: self.hint(),
            key,
            badge,
            asked,
            enabled,
            ..Tile::new(Id::new(("song-footer", self as u8)), name, icon, color)
        }
        .show(ui, area, u)
    }
}

/// The chosen mods, over their button.
pub(super) fn bubble(
    ui: &Ui,
    button: Rect,
    u: f32,
    mods: &[String],
    picked: &ritsu_contracts::picked::Picked,
) {
    if mods.is_empty() {
        return;
    }
    let p = ui.painter();
    let chips = Chips::new(ui.ctx(), u, mods, 60. * u, 5);
    let width = chips.width(ui.ctx()) + 1.8 * u;
    let cell = Rect::from_min_size(
        pos2(button.left() + 1. * u, button.top() - 3.7 * u),
        vec2(width.max(8. * u), 3.2 * u),
    );
    Panel::new(RAISED)
        .rounded(0.7 * u)
        .slanted()
        .shadow(vec2(0., 0.2 * u), 0.8 * u, Color32::from_black_alpha(110))
        .paint(p, Region::new(slanted(cell)));
    chips.paint_with_tips(
        ui,
        Id::new("song-active-mod"),
        cell.left() + 0.9 * u,
        cell.center().y,
        |code| crate::mods::tooltip(picked, code),
    );
}
