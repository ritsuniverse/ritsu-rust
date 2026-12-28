//! What the menu shows and what its keys do. Nothing here is drawn.
use egui::Key;
use ritsu_framework::ui::cue::Cue;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum View {
    /// The logo alone.
    #[default]
    Closed,
    Top,
    Create,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Item {
    Logo,
    Settings,
    Play,
    Library,
    Create,
    Exit,
    Back,
    Editor,
    SkinWorkshop,
    InterfaceWorkshop,
    Mapperatorinator,
    Resume,
    Queue,
    Catalogue,
    Link,
}
use Item::*;
impl Item {
    /// The last play and the queue say it themselves as they start.
    pub fn cue(self) -> Option<Cue> {
        match self {
            Logo => Some(Cue::Logo),
            Back => Some(Cue::Fold),
            Resume | Queue => None,
            Settings | Exit | Catalogue | Link => Some(Cue::Press),
            _ => Some(Cue::Menu),
        }
    }
}

impl View {
    /// In the order of the screen.
    pub fn buttons(self, stacked: bool) -> &'static [Item] {
        match (self, stacked) {
            (Self::Closed, _) => &[],
            (Self::Top, false) => &[Settings, Play, Library, Create, Exit],
            (Self::Top, true) => &[Play, Library, Create, Settings, Exit],
            (Self::Create, false) => &[
                Back,
                Editor,
                SkinWorkshop,
                InterfaceWorkshop,
                Mapperatorinator,
            ],
            (Self::Create, true) => &[
                Editor,
                SkinWorkshop,
                InterfaceWorkshop,
                Mapperatorinator,
                Back,
            ],
        }
    }
}

/// The item reached with an arrow. In a row, left and right follow the buttons
/// and down reaches the cards. In a stack, up and down go through both.
pub(super) fn walk(
    focus: Option<Item>,
    key: Key,
    buttons: &[Item],
    cards: &[Item],
    stacked: bool,
) -> Option<Item> {
    let find = |list: &[Item]| focus.and_then(|item| list.iter().position(|&i| i == item));
    let (on, low) = (find(buttons), find(cards));
    let turn = |list: &[Item], at: usize, forward: bool| {
        let step = if forward { 1 } else { list.len() - 1 };
        Some(list[(at + step) % list.len()])
    };
    let forward = matches!(key, Key::ArrowDown | Key::ArrowRight);
    match key {
        Key::ArrowLeft | Key::ArrowRight => match (low, on) {
            (Some(at), _) => turn(cards, at, forward),
            (_, Some(at)) if !stacked => turn(buttons, at, forward),
            (_, Some(_)) => focus,
            _ if stacked => buttons.first().copied(),
            _ => buttons.get(usize::from(forward)).copied(),
        },
        Key::ArrowUp | Key::ArrowDown if stacked => {
            let end = if forward {
                buttons.first()
            } else {
                buttons.last()
            };
            match on {
                Some(at) if forward && at + 1 < buttons.len() => Some(buttons[at + 1]),
                Some(at) if !forward && at > 0 => Some(buttons[at - 1]),
                Some(_) => cards.first().or(end).copied(),
                None => end.copied(),
            }
        }
        Key::ArrowDown if low.is_none() => cards.first().or(buttons.get(1)).copied(),
        Key::ArrowUp if on.is_none() => buttons.get(1).copied(),
        _ => focus,
    }
}

/// Tab goes through everything, in the order of the screen.
pub(super) fn tab(
    focus: Option<Item>,
    back: bool,
    buttons: &[Item],
    cards: &[Item],
) -> Option<Item> {
    let all: Vec<_> = buttons.iter().chain(cards).copied().collect();
    let at = focus.and_then(|item| all.iter().position(|&i| i == item));
    match (at, back) {
        (Some(at), false) => all.get(at + 1).or(all.first()),
        (Some(at), true) => all.get(at.wrapping_sub(1)).or(all.last()),
        (None, false) => all.first(),
        (None, true) => all.last(),
    }
    .copied()
}
