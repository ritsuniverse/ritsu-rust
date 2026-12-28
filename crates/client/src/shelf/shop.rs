//! What the catalogues answered, and what is asked of them. Desktop does the
//! asking: nothing leaves the computer before the player opens this screen.
use crate::presentation::lazer::Cover;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use ritsu_contracts::catalogue::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// Seconds without typing before a search.
const PAUSE: f64 = 0.45;
/// Covers kept in memory.
const COVERS: usize = 96;
/// Pages read in a row when the ones before have nothing to show.
const EMPTY: u8 = 4;

#[derive(Default)]
pub(crate) struct Shop {
    pub query: Query,
    /// The last search sent, and whether its answer is still awaited.
    asked: Option<Query>,
    waiting: bool,
    typed: Option<f64>,
    pub sets: Vec<Set>,
    next: Option<Cursor>,
    pub error: Option<String>,
    pub health: Health,
    /// The mode of the bar, when it was last looked at.
    pub mode: Option<ritsu_contracts::profiles::Ruleset>,
    /// The next page was asked for.
    pub onward: bool,
    /// The second line of filters.
    pub more: bool,
    pub hide: bool,
    /// Where the downloads go.
    pub into: Option<u64>,
    empty: u8,
    covers: HashMap<Media, Option<TextureHandle>>,
    order: VecDeque<Media>,
    wanted: Vec<Media>,
    coming: HashSet<Media>,
    /// What is listened to.
    pub ear: Option<Media>,
    /// A new list starts from its top.
    pub fresh: bool,
}

impl Shop {
    /// Filters of the second line that change something.
    pub fn extras(&self) -> usize {
        let (query, usual) = (&self.query, Query::default());
        [
            query.genre != 0,
            query.language != 0,
            query.video,
            query.storyboard,
            query.converts,
            query.torii != usual.torii,
            query.ai != usual.ai,
            query.explicit,
        ]
        .into_iter()
        .filter(|on| *on)
        .count()
    }

    pub fn type_text(&mut self, text: &str, now: f64) {
        if self.query.text != text {
            self.query.text = text.into();
            self.typed = Some(now);
        }
    }
    /// Without waiting for the end of the typing.
    pub fn hurry(&mut self) {
        self.typed = None;
    }
    pub fn again(&mut self) {
        self.asked = None;
        self.error = None;
    }
    pub fn loading(&self) -> bool {
        self.waiting || self.asked.as_ref() != Some(&self.query)
    }
    pub fn can_go_on(&self) -> bool {
        self.next.is_some() && !self.loading()
    }

    /// The next search to send, or when to look again.
    pub fn due(&mut self, now: f64) -> Result<Request, Option<f64>> {
        if self.asked.as_ref() == Some(&self.query) {
            return Err(None);
        }
        if let Some(left) = self.typed.map(|at| at + PAUSE - now)
            && left > 0.
        {
            return Err(Some(left));
        }
        self.typed = None;
        self.asked = Some(self.query.clone());
        self.waiting = true;
        self.error = None;
        self.empty = 0;
        Ok(Request::Search(self.query.clone(), None))
    }

    pub fn go_on(&mut self) -> Option<Request> {
        if !self.can_go_on() {
            return None;
        }
        self.waiting = true;
        Some(Request::Search(self.query.clone(), self.next.clone()))
    }
    /// The same, when all that came is hidden.
    pub fn fill(&mut self, shown: usize) -> Option<Request> {
        if shown >= 12 || self.empty >= EMPTY {
            return None;
        }
        let request = self.go_on()?;
        self.empty += 1;
        Some(request)
    }

    pub fn found(&mut self, found: Found) {
        self.health = found.health;
        // The player already asked for something else.
        if self.asked.as_ref() != Some(&found.query) {
            return;
        }
        self.waiting = false;
        match found.page {
            Ok(page) => {
                if !found.more {
                    self.sets.clear();
                    self.fresh = true;
                }
                self.next = page.next;
                self.error = None;
                // Torii starts every page with its own beatmaps.
                let known: HashSet<_> = self.sets.iter().map(|set| set.id).collect();
                let new = page.sets.into_iter().filter(|set| !known.contains(&set.id));
                self.sets.extend(new);
            }
            Err(error) => {
                if !found.more {
                    self.sets.clear();
                    self.next = None;
                }
                self.error = Some(error);
            }
        }
    }

    /// Asks for it when it is not there yet.
    pub fn cover(&mut self, media: Media) -> Option<Cover> {
        if let Some(known) = self.covers.get(&media) {
            return known.as_ref().map(Cover::of);
        }
        if !self.coming.contains(&media) && !self.wanted.contains(&media) {
            self.wanted.push(media);
        }
        None
    }
    /// At the start of a frame: only what it shows matters.
    pub fn forget_wanted(&mut self) {
        self.wanted.clear();
    }
    pub fn take_wanted(&mut self, most: usize) -> Vec<Media> {
        let count = most.min(self.wanted.len());
        let taken: Vec<_> = self.wanted.drain(..count).collect();
        self.coming.extend(&taken);
        taken
    }
    pub fn set_cover(&mut self, ctx: &Context, media: Media, image: Option<ColorImage>) {
        self.coming.remove(&media);
        while self.order.len() >= COVERS {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            self.covers.remove(&old);
        }
        let load = |image| crate::load_texture(ctx, "online-cover", image, TextureOptions::LINEAR);
        self.order.push_back(media);
        self.covers.insert(media, image.map(load));
    }
    /// Those that never came are asked again on the next visit.
    pub fn forget_failures(&mut self) {
        self.covers.retain(|_, cover| cover.is_some());
        let covers = &self.covers;
        self.order.retain(|media| covers.contains_key(media));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ritsu_contracts::profiles::Ruleset;

    pub(crate) fn online(id: u64) -> Set {
        Set {
            id,
            title: format!("Song {id}"),
            artist: "Somebody".into(),
            creator: "Mapper".into(),
            status: Some(1),
            charts: [("Easy", 1.8), ("Hard", 3.6), ("Extra", 6.2)]
                .map(|(name, stars)| Chart {
                    name: name.into(),
                    stars,
                    mode: Ruleset::Osu,
                })
                .into(),
            seconds: 184,
            bpm: 175.,
            media: Media {
                source: Source::Torii,
                id,
                local: false,
            },
        }
    }
    pub(crate) fn page(ids: std::ops::Range<u64>, more: bool) -> Page {
        Page {
            source: Source::Torii,
            sets: ids.map(online).collect(),
            next: more.then(|| Cursor(Source::Torii, "next".into())),
            total: None,
        }
    }
    fn answer(shop: &mut Shop, page: Result<Page, String>, more: bool) {
        let query = shop.asked.clone().unwrap();
        shop.found(Found {
            query,
            more,
            page,
            health: Health::default(),
        });
    }

    #[test]
    fn a_search_waits_for_the_end_of_the_typing() {
        let mut shop = Shop::default();
        assert!(shop.due(0.).is_ok(), "the first list comes at once");
        assert_eq!(shop.due(0.).unwrap_err(), None);
        shop.type_text("ab", 1.);
        assert!(shop.due(1.1).unwrap_err().is_some());
        shop.type_text("abc", 1.4);
        assert!(shop.due(1.5).is_err());
        let Ok(Request::Search(query, None)) = shop.due(1.9) else {
            panic!("not sent");
        };
        assert_eq!(query.text, "abc");
        shop.type_text("abcd", 2.);
        shop.hurry();
        assert!(shop.due(2.).is_ok(), "Enter does not wait");
        shop.query.video = true;
        assert!(shop.due(2.).is_ok(), "nor does a filter");
    }

    #[test]
    fn pages_add_up_without_repeating_a_beatmap() {
        let mut shop = Shop::default();
        shop.due(0.).unwrap();
        assert!(shop.loading() && shop.go_on().is_none());
        answer(&mut shop, Ok(page(0..3, true)), false);
        assert!(std::mem::take(&mut shop.fresh));
        assert!(shop.go_on().is_some() && shop.go_on().is_none());
        answer(&mut shop, Ok(page(2..5, false)), true);
        let ids: Vec<_> = shop.sets.iter().map(|set| set.id).collect();
        assert_eq!(ids, [0, 1, 2, 3, 4]);
        assert!(!shop.fresh && !shop.can_go_on());
    }

    #[test]
    fn an_answer_to_an_older_question_changes_nothing() {
        let mut shop = Shop::default();
        shop.due(0.).unwrap();
        let old = shop.asked.clone().unwrap();
        shop.query.genre = 3;
        shop.due(0.).unwrap();
        shop.found(Found {
            query: old,
            more: false,
            page: Ok(page(0..3, false)),
            health: Health {
                torii: Some(true),
                hinai: None,
            },
        });
        assert!(shop.sets.is_empty() && shop.loading());
        assert_eq!(shop.health.torii, Some(true));
        answer(&mut shop, Err(UNREACHABLE.into()), false);
        assert!(shop.error.is_some() && !shop.loading());
        shop.again();
        assert!(shop.due(0.).is_ok());
    }

    #[test]
    fn hidden_pages_are_followed_a_few_times_only() {
        let mut shop = Shop::default();
        shop.due(0.).unwrap();
        let mut pages = 0;
        loop {
            answer(&mut shop, Ok(page(pages..pages + 1, true)), pages > 0);
            if shop.fill(0).is_none() {
                break;
            }
            pages += 1;
        }
        assert_eq!(pages, u64::from(EMPTY));
        assert!(shop.go_on().is_some(), "the player still can");
    }

    #[test]
    fn covers_are_asked_once_and_the_oldest_leave() {
        let ctx = Context::default();
        let mut shop = Shop::default();
        let media = |id| online(id).media;
        for id in 0..4 {
            assert!(shop.cover(media(id)).is_none());
            assert!(shop.cover(media(id)).is_none());
        }
        assert_eq!(shop.take_wanted(3).len(), 3);
        shop.forget_wanted();
        assert!(shop.cover(media(0)).is_none());
        assert!(shop.take_wanted(9).is_empty(), "it is on its way");
        let image = || Some(ColorImage::new([2, 2], egui::Color32::WHITE));
        shop.set_cover(&ctx, media(0), image());
        assert!(shop.cover(media(0)).is_some());
        shop.set_cover(&ctx, media(1), None);
        assert!(shop.cover(media(1)).is_none() && shop.take_wanted(9).is_empty());
        shop.forget_failures();
        shop.cover(media(1));
        assert_eq!(shop.take_wanted(9), [media(1)]);
        for id in 100..100 + COVERS as u64 {
            shop.set_cover(&ctx, media(id), image());
        }
        assert!(shop.cover(media(0)).is_none());
        assert!(shop.cover(media(100)).is_some());
    }
}
