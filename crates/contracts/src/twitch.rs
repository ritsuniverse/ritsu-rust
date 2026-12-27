//! Session requests adapted from RitsuTwitchRules and RitsuTwitchLinks (MIT).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub channel: String,
    pub open: bool,
    pub limit: usize,
    pub per_viewer: usize,
    pub min_stars: f64,
    pub max_stars: f64,
    pub blocked: String,
    /// A word in the corner when a viewer asks for a beatmap.
    pub notify: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: String::new(),
            open: true,
            limit: 10,
            per_viewer: 3,
            min_stars: 0.,
            max_stars: 10.,
            blocked: String::new(),
            notify: true,
        }
    }
}

impl Settings {
    pub fn login(&self) -> Option<String> {
        let input = self.channel.trim().to_ascii_lowercase();
        let host = input
            .strip_prefix("https://")
            .or_else(|| input.strip_prefix("http://"))
            .unwrap_or(&input);
        let login = host
            .strip_prefix("www.")
            .unwrap_or(host)
            .strip_prefix("twitch.tv/")
            .and_then(|path| path.split(['/', '?', '#']).next())
            .unwrap_or(input.trim_start_matches('#'));
        (login.len() >= 4 && valid_user(login)).then(|| login.to_owned())
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.enabled && self.login().is_none() {
            return Err("Enter a Twitch channel (4–25 letters, digits or underscores)".into());
        }
        if !(1..=50).contains(&self.limit)
            || !(1..=10).contains(&self.per_viewer)
            || !(0.0..=10.).contains(&self.min_stars)
            || !(self.min_stars..=10.).contains(&self.max_stars)
            || self.blocked.len() > 4096
            || self.channel.len() > 256
        {
            return Err("Invalid Twitch request limits".into());
        }
        Ok(())
    }
    pub fn blocks(&self, user: &str) -> bool {
        self.blocked
            .split(|c: char| c.is_whitespace() || c == ',')
            .any(|name| name.trim_start_matches('@').eq_ignore_ascii_case(user))
    }
    pub fn allows(&self, stars: f64) -> bool {
        stars.is_finite()
            && stars >= self.min_stars
            && (self.max_stars >= 10. || stars <= self.max_stars)
    }
}

pub fn valid_user(user: &str) -> bool {
    (1..=25).contains(&user.len()) && user.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Link {
    pub map: Option<u32>,
    pub set: Option<u32>,
}

impl Link {
    pub fn parse(token: &str) -> Option<Self> {
        fn id(s: &str) -> Option<u32> {
            s.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| s.parse::<u32>().ok())
                .flatten()
                .filter(|v| (1..=i32::MAX as u32).contains(v))
        }
        let text = token
            .trim_start_matches(['(', '<', '[', '"', '\''])
            .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '>', '"', '\''])
            .to_ascii_lowercase();
        let url = text
            .strip_prefix("https://")
            .or_else(|| text.strip_prefix("http://"))
            .unwrap_or(&text);
        let path = url.strip_prefix("osu.ppy.sh/")?;
        let (kind, tail) = path.strip_suffix('/').unwrap_or(path).split_once('/')?;
        match kind {
            "beatmaps" | "b" => Some(Self {
                map: Some(id(tail)?),
                set: None,
            }),
            "s" => Some(Self {
                map: None,
                set: Some(id(tail)?),
            }),
            "beatmapsets" => {
                let (set, fragment) = tail
                    .split_once('#')
                    .map_or((tail, None), |(a, b)| (a, Some(b)));
                let mut map = None;
                if let Some(fragment) = fragment {
                    let mode = if let Some((mode, num)) = fragment.split_once('/') {
                        map = Some(id(num)?);
                        mode
                    } else {
                        fragment
                    };
                    if !(1..=10).contains(&mode.len())
                        || !mode.bytes().all(|b| b.is_ascii_alphabetic())
                    {
                        return None;
                    }
                }
                Some(Self {
                    map,
                    set: Some(id(set)?),
                })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Command {
    Accept(u64),
    Dismiss(u64),
    Search(u64),
    /// Whether links of the chat are read. Remembered at once.
    Open(bool),
    /// Whether the chat is read at all. Remembered at once.
    Enable(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    Connecting,
    Connected,
    Retrying,
}

#[derive(Default, Debug, Clone)]
pub struct Status {
    pub state: State,
    pub connection: String,
    pub requests: Vec<Request>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub id: u64,
    pub viewer: String,
    /// What is known of it while `row` is empty.
    pub title: String,
    /// In the library on screen.
    pub row: Option<usize>,
    /// Address of its page.
    pub link: String,
    pub resolving: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_and_bounded() {
        let mut s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.enabled);
        assert!(s.validate().is_ok());
        s.enabled = true;
        for invalid in [
            "",
            "abc",
            "some\r\nJOIN #other",
            "x.twitch.tv/channel",
            "twitch.tv.evil/channel",
        ] {
            s.channel = invalid.into();
            assert!(s.validate().is_err());
        }
        s.channel = "https://www.Twitch.tv/Chat_123/videos".into();
        assert_eq!(s.login().as_deref(), Some("chat_123"));
        s.blocked = "one, @Two three".into();
        assert!(s.blocks("TWO"));
        assert!(!s.blocks("tw"));
        assert!(s.allows(11.));
        s.max_stars = 4.;
        assert!(!s.allows(4.1));
        s.limit = 51;
        assert!(s.validate().is_err());
    }
    #[test]
    fn strictly_numeric_links() {
        assert_eq!(
            Link::parse("(https://osu.ppy.sh/beatmapsets/42#mania/78)."),
            Some(Link {
                map: Some(78),
                set: Some(42)
            })
        );
        assert_eq!(Link::parse("osu.ppy.sh/s/42/").unwrap().set, Some(42));
        assert_eq!(Link::parse("osu.ppy.sh/b/78").unwrap().map, Some(78));
        for bad in [
            "sub.osu.ppy.sh/b/123",
            "osu.ppy.sh.evil/b/1",
            "osu.ppy.sh/b/0",
            "osu.ppy.sh/b/1/2",
            "osu.ppy.sh/beatmapsets/1#osu/2x",
            "osu.ppy.sh/b/2147483648",
        ] {
            assert_eq!(Link::parse(bad), None);
        }
    }
}
