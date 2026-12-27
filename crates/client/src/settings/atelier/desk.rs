//! The HUD of the skin that is open in the Skin Workshop, arranged with the
//! same hands as the screens of the other one.
use super::*;
use ritsu_contracts::{interface::SkinHud, run::HudLook};

#[derive(Default)]
pub(crate) struct Desk {
    host: Host,
    atelier: Atelier,
    /// As the skin had it when the frame began.
    given: Option<SkinHud>,
    before: HudLook,
    known: bool,
}

impl Desk {
    /// `skin` is empty for Argon.
    pub fn enter(&mut self, ctx: &Context, settings: &Settings, own: Option<&SkinHud>, skin: &str) {
        if !std::mem::replace(&mut self.known, true) {
            self.atelier.on = Seen::Play;
            self.atelier.fit(ctx.screen_rect());
        }
        let host = &mut self.host;
        host.ctx = ctx.clone();
        host.typing = false;
        skin.clone_into(&mut host.skin);
        host.now.clone_from(settings);
        host.now.show_hud = true;
        host.now.set_skin_hud(own.cloned());
        self.given = own.cloned();
        self.before = host.now.hud_look();
        self.atelier.tried = None;
    }
    /// What the skin has now, when this frame changed it.
    pub fn leave(&mut self) -> Option<Option<SkinHud>> {
        self.host.now.own_hud_look(self.before);
        self.host.asked.clear();
        let own = self.host.now.skin_hud();
        (own != self.given).then_some(own)
    }
    /// A choice of the library under the pointer.
    pub fn tried(&self) -> Option<Option<SkinHud>> {
        let mut tried = self.atelier.tried.clone()?;
        tried.own_hud_look(self.host.now.hud_look());
        Some(tried.skin_hud())
    }
    pub fn found(&mut self, seen: Vec<arrange::Seen>) {
        self.atelier.found(seen);
    }

    /// Where the game is drawn in the stage, with the shape of the window.
    pub fn place(&mut self, ui: &Ui, stage: Rect, full: bool, u: f32) -> Rect {
        self.atelier.full = full;
        let room = if full { stage } else { stage.shrink(1.6 * u) };
        let area = self.atelier.shaped(room);
        self.atelier.place = Some(area);
        around(ui, stage, area);
        area
    }
    /// Of the stage, for the choices.
    pub fn share(stage: Rect) -> f32 {
        library::share(stage)
    }
    pub fn shapes() -> [&'static str; 4] {
        SHAPES.map(|shape| shape.0)
    }
    pub fn shape(&mut self) -> &mut usize {
        &mut self.atelier.shape
    }
    pub fn snap(&mut self) -> &mut bool {
        &mut self.atelier.snap
    }

    pub fn stage(&mut self, ui: &Ui, area: Rect, u: f32) {
        self.atelier.stage(ui, &mut self.host, area, u);
    }
    pub fn choices(&mut self, ui: &mut Ui, area: Rect, u: f32) {
        self.atelier.choices(ui, &mut self.host, area, u);
    }
    pub fn inspector(&mut self, ui: &mut Ui, area: Rect, u: f32) {
        self.atelier.inspector(ui, &mut self.host, area, u);
    }
    /// The menu of a part, the name of a group, and the keys.
    pub fn over(&mut self, ctx: &Context, u: f32) {
        self.atelier.menu(ctx, &mut self.host, u);
        let mut done = Done::default();
        self.atelier.question(ctx, &mut self.host, u, &mut done);
        self.atelier.notice(ctx, ctx.screen_rect(), u);
        if !self.atelier.busy(ctx) && !self.host.typing && !ctx.wants_keyboard_input() {
            self.atelier.part_keys(ctx, &mut self.host);
        }
    }

    pub fn asks(&self) -> bool {
        self.atelier.ask.is_some()
    }
    pub fn typing(&self) -> bool {
        self.host.typing
    }
    /// True when a part was chosen.
    pub fn let_go(&mut self) -> bool {
        self.atelier.hold = None;
        !std::mem::take(&mut self.atelier.chosen).is_empty()
    }
}
