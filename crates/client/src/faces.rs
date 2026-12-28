//! The pictures of the local profiles, wherever a player is named.
use crate::gameplay::extras::hue;
use egui::{Align2, Color32, Context, Id, Painter, Rect, TextureHandle};
use ritsu_framework::ui::{Gradient, Label, Panel, Picture, Region, colors::TEXT};

fn key(profile: &str) -> Id {
    Id::new(("profile-face", profile))
}

pub(crate) fn keep(ctx: &Context, profile: &str, picture: Option<TextureHandle>) {
    ctx.data_mut(|d| d.insert_temp(key(profile), picture));
}

/// The picture of a profile, or the first letter of its name on its colour.
pub(crate) fn paint(p: &Painter, rect: Rect, round: f32, profile: &str, name: &str) {
    let shape = Panel::new(hue(name)).rounded(round);
    let known = p
        .ctx()
        .data(|d| d.get_temp::<Option<TextureHandle>>(key(profile)));
    if let Some(texture) = known.flatten() {
        let picture = Picture {
            texture: texture.id(),
            size: texture.size_vec2(),
            tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
        };
        shape.picture(picture).paint(p, Region::new(rect));
        return;
    }
    let color = hue(name);
    shape
        .gradient(Gradient::vertical(color.lerp_to_gamma(TEXT, 0.2), color))
        .paint(p, Region::new(rect));
    let first = name.chars().next().unwrap_or('?').to_uppercase();
    let letter = Label::new(rect.height() * 0.46, TEXT).weight(800);
    letter.at(p, rect.center(), Align2::CENTER_CENTER, &first.to_string());
}
