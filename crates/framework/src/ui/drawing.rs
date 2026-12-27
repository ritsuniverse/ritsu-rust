//! Icons as SVG paths, drawn like letters: once, on whole pixels.
//! Most outlines come from Lucide 0.468 (ISC, see assets/Lucide-ISC.txt).
use super::label::engine::Engine;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Vec2, pos2, vec2};
use zeno::{Cap, Command, Fill, Join, Mask, Stroke, Style};

/// Each path starts with a move. Commands: M L H V C S A Z, in both cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Drawing {
    path: &'static str,
    /// Strokes taken away from it.
    cut: &'static str,
    /// Closed shapes are filled.
    full: bool,
}

pub const GEAR: Drawing = Drawing::full("M10.71 5.94L11 2.05L13 2.05L13.29 5.94L15.37 6.8L18.33 4.26L19.74 5.67L17.2 8.63L18.06 10.71L21.95 11L21.95 13L18.06 13.29L17.2 15.37L19.74 18.33L18.33 19.74L15.37 17.2L13.29 18.06L13 21.95L11 21.95L10.71 18.06L8.63 17.2L5.67 19.74L4.26 18.33L6.8 15.37L5.94 13.29L2.05 13L2.05 11L5.94 10.71L6.8 8.63L4.26 5.67L5.67 4.26L8.63 6.8Z").cut("M12 10.1a1.9 1.9 0 1 0 0 3.8 1.9 1.9 0 0 0 0-3.8ZM12 11.2a0.8 0.8 0 1 0 0 1.6 0.8 0.8 0 0 0 0-1.6Z");
pub const HOUSE: Drawing = Drawing::full("M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z").cut("M11 22v-7M13 22v-7M12 22v-7");
pub const FOLDER: Drawing = Drawing::full(
    "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
);
pub const DOWNLOAD: Drawing =
    Drawing::full("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3");
pub const SEARCH: Drawing = Drawing::full("M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14M21 21l-6-6");
pub const NOTE: Drawing = Drawing::full(
    "M9 18V5l12-2v13M6 15a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM18 13a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
);
pub const BELL: Drawing = Drawing::full(
    "M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326ZM10.268 21a2 2 0 0 0 3.464 0",
);
pub const USER: Drawing =
    Drawing::full("M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2ZM12 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z");
pub const CHECK: Drawing = Drawing::full("M20 6L9 17l-5-5");
pub const PLUS: Drawing = Drawing::full("M5 12h14M12 5v14");
pub const GLOBE: Drawing = Drawing::full(
    "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20M2 12h20",
);
pub const PLAY: Drawing =
    Drawing::full("M6 4.6a1 1 0 0 1 1.52-.85l12 7.4a1 1 0 0 1 0 1.7l-12 7.4A1 1 0 0 1 6 19.4Z");
/// A circle with a 1 inside.
pub const CIRCLED_ONE: Drawing =
    Drawing::line("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20ZM9.6 9.4L12.6 7.2V16.8");
pub const PAUSE: Drawing = Drawing::full(
    "M6 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1v-14a1 1 0 0 1 1-1ZM16 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1v-14a1 1 0 0 1 1-1Z",
);
pub const NEXT: Drawing =
    Drawing::full("M5 5a1 1 0 0 1 1.6-.8l9 7a1 1 0 0 1 0 1.6l-9 7A1 1 0 0 1 5 19ZM20 5v14");
pub const PREVIOUS: Drawing =
    Drawing::full("M19 5a1 1 0 0 0-1.6-.8l-9 7a1 1 0 0 0 0 1.6l9 7A1 1 0 0 0 19 19ZM4 5v14");
pub const SHUFFLE: Drawing = Drawing::full(
    "M18 14l4 4-4 4M18 2l4 4-4 4M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22M2 6h1.972a4 4 0 0 1 3.6 2.2M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45",
);
pub const LIST: Drawing =
    Drawing::full("M21 15V6M18.5 13a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5ZM12 12H3M16 6H3M12 18H3");
pub const SOUND: Drawing = Drawing::full(
    "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298ZM16 9a5 5 0 0 1 0 6M19.364 18.364a9 9 0 0 0 0-12.728",
);
pub const MUTE: Drawing = Drawing::full(
    "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298ZM22 9l-6 6M16 9l6 6",
);
pub const WARNING: Drawing =
    Drawing::full("M21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z")
        .cut("M12 9v4M12 16.7a0.3 0.3 0 1 0 0 0.6 0.3 0.3 0 0 0 0-0.6Z");
pub const QUEUE: Drawing = Drawing::full("M11 12H3M16 6H3M16 18H3M18 9v6M21 12h-6");
pub const SLIDERS: Drawing =
    Drawing::line("M21 5h-7M10 5H3M21 12h-9M8 12H3M21 19h-5M12 19H3M14 3v4M8 10v4M16 17v4");
pub const TRASH: Drawing = Drawing::full(
    "M3 6h18M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6Z",
)
.cut("M10 11v6M14 11v6");
pub const BACK: Drawing = Drawing::full("M15 18l-6-6 6-6");
pub const CROSS: Drawing = Drawing::full("M18 6L6 18M6 6l12 12");
pub const BRUSH: Drawing = Drawing::full(
    "M9.06 11.9l8.07-8.06a2.85 2.85 0 1 1 4.03 4.03l-8.06 8.08ZM7.07 14.94c-1.66 0-3 1.35-3 3.02 0 1.33-2.5 1.52-2 2.02 1.08 1.1 2.49 2.02 4 2.02 2.2 0 4-1.8 4-4.04a3.01 3.01 0 0 0-3-3.02Z",
);
pub const PENCIL: Drawing = Drawing::full("M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497Z").cut("M14 4l6 6");
pub const RINGS: Drawing = Drawing::full("M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2Z").cut("M13.5 6.1a0.4 0.4 0 1 0 0 0.8 0.4 0.4 0 0 0 0-0.8ZM17.5 10.1a0.4 0.4 0 1 0 0 0.8 0.4 0.4 0 0 0 0-0.8ZM8.5 7.1a0.4 0.4 0 1 0 0 0.8 0.4 0.4 0 0 0 0-0.8ZM6.5 12.1a0.4 0.4 0 1 0 0 0.8 0.4 0.4 0 0 0 0-0.8Z");
pub const WINDOW: Drawing = Drawing::full(
    "M4 3h5a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1ZM15 3h5a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1ZM15 12h5a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1ZM4 16h5a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1Z",
);
pub const WAND: Drawing = Drawing::full("M21.64 3.64l-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72ZM5 6v4M19 14v4M10 2v2M7 8H3M21 16h-4M11 3H9").cut("M13 6l5 5");
pub const BULB: Drawing = Drawing::full(
    "M9 14c-.2-1-.8-1.8-1.5-2.5C6.2 10.2 6 9 6 8a6 6 0 0 1 12 0c0 1.3-.5 2.6-1.5 3.5-.8.7-1.3 1.5-1.5 2.5ZM9 18h6M10 22h4",
);
pub const CHART: Drawing = Drawing::full("M3 3v16a2 2 0 0 0 2 2h16M18 17V9M13 17V5M8 17v-3");
pub const CALCULATOR: Drawing =
    Drawing::full("M6 2h12a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2h-12a2 2 0 0 1-2-2v-16a2 2 0 0 1 2-2Z")
        .cut("M8 6.5h8M8 12h.1M12 12h.1M16 12h.1M8 17h.1M12 17h.1M16 17h.1");
pub const HEART: Drawing = Drawing::full(
    "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z",
);
/// The heart of what is not a favourite.
pub const HEART_LINE: Drawing = Drawing::line(
    "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z",
);
pub const BOOK: Drawing =
    Drawing::full("M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2Z")
        .cut("M6.75 17.5H18v2H6.75a1 1 0 0 1 0-2Z");
pub const EYE_CLOSED: Drawing = Drawing::line(
    "M15 18l-.72-3.25M2 8a10.65 10.65 0 0 0 20 0M20 15l-1.73-2.05M4 15l1.73-2.05M9 18l.72-3.25",
);
pub const CLOCK: Drawing = Drawing::line("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20ZM12 6v6l4 2");
pub const TROPHY: Drawing = Drawing::full(
    "M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2Z",
);
pub const STAR: Drawing = Drawing::full(
    "M12 2.4l2.85 6.1 6.65.85-4.9 4.6 1.3 6.65L12 17.3l-5.9 3.3 1.3-6.65-4.9-4.6 6.65-.85Z",
);
pub const RETRY: Drawing =
    Drawing::full("M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8M3 3v5h5");
pub const SMART: Drawing = Drawing::full(
    "M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14Z",
);
/// Half of it is full.
pub const MODS: Drawing = Drawing::full("M12 3a9 9 0 0 0 0 18ZM12 3a9 9 0 0 1 0 18");
/// A hit circle.
pub const TARGET: Drawing = Drawing::line(
    "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Z",
);
/// One with its approach circle.
pub const CIRCLE: Drawing = Drawing::line(
    "M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19ZM12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10Z",
);
pub const SLIDER: Drawing = Drawing::line(
    "M6 11.5a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM9.6 13.6C12 9.5 13.5 5 18 5M18 2a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
);
pub const SPINNER: Drawing =
    Drawing::line("M12 3a9 9 0 1 1-8.4 5.8M3 3.5l.6 5.3 5-1.6M12 11a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z");
pub const CURSOR: Drawing = Drawing::full("M4 3l6.5 17 2.6-7 7-2.6Z");
pub const METRONOME: Drawing = Drawing::line("M9 3h6l4 18h-14ZM6.5 15h11M12 15l6-8");
pub const UNDO: Drawing = Drawing::full("M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11");
pub const REDO: Drawing = Drawing::full("M15 14l5-5-5-5M20 9H9.5a5.5 5.5 0 0 0 0 11H13");
pub const GRIP: Drawing = Drawing::full("M5 9h14M5 15h14");
pub const GROUP: Drawing = Drawing::line("M4 4h11v11h-11ZM9 19.5h10.5v-10.5");
pub const DOTS: Drawing = Drawing::full(
    "M5 11.4a.6.6 0 1 0 0 1.2 .6.6 0 0 0 0-1.2ZM12 11.4a.6.6 0 1 0 0 1.2 .6.6 0 0 0 0-1.2ZM19 11.4a.6.6 0 1 0 0 1.2 .6.6 0 0 0 0-1.2Z",
);
pub const DOWN: Drawing = Drawing::full("M12 5v14M19 12l-7 7-7-7");
pub const UP: Drawing = Drawing::full("M12 19V5M5 12l7-7 7 7");
pub const HELP: Drawing = Drawing::full("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18Z")
    .cut("M9.2 9.3a2.9 2.9 0 0 1 5.6 0.9c0 1.9-2.8 2.4-2.8 4M12 17v.1");
pub const TWITCH: Drawing = Drawing::line("M3 2H21V15L16 19H11L6 22V19H3ZM10 7V12M15 7V12");
pub const CHAT: Drawing =
    Drawing::full("M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2Z");
pub const KEYBOARD: Drawing =
    Drawing::full("M4 4.5h16a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2h-16a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2Z")
        .cut("M7 9h.1M12 9h.1M17 9h.1M7.5 15h9");
pub const LINK: Drawing = Drawing::line(
    "M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71",
);
pub const WRENCH: Drawing = Drawing::full(
    "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z",
);
pub const MONITOR: Drawing = Drawing::full(
    "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-16a2 2 0 0 1-2-2v-10a2 2 0 0 1 2-2ZM8 21h8M12 17v4",
);
pub const GAMEPAD: Drawing = Drawing::full(
    "M17.32 5H6.68a4 4 0 0 0-3.98 3.59C2.6 9.42 2 14.46 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.41-1.41A2 2 0 0 1 9.83 16h4.34a2 2 0 0 1 1.41.59L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.55-.6-6.58-.7-7.41A4 4 0 0 0 17.32 5Z",
)
.cut("M6 11h4M8 9v4M15 12h.1M18 10h.1");
/// What went wrong with a note: outside, early, late, nothing, blocked by the
/// one before, released, and left on the way.
pub const OUTSIDE: Drawing = Drawing::line("M12 4a8 8 0 1 0 8 8M12 12l8-8M20 4h-5M20 4v5");
/// Leads to a place.
pub const SHOW: Drawing = Drawing::full("M5 12h13M13 6.5L18.5 12L13 17.5");
pub const EARLY: Drawing = Drawing::line("M20 5v14M15 12H4M8 8l-4 4 4 4");
pub const LATE: Drawing = Drawing::line("M4 5v14M9 12h11M16 8l4 4-4 4");
pub const NOTHING: Drawing =
    Drawing::line("M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM6.500 6.500l11 11");
pub const PIN: Drawing = Drawing::line("M12 16v5M8 3h8M9.5 3v6l-3 4v3h11v-3l-3-4V3");
pub const LOCK: Drawing = Drawing::line("M6 11h12v9h-12ZM8.500 11v-3a3.500 3.500 0 0 1 7 0v3");
pub const RELEASED: Drawing = Drawing::line("M12 20v-12M7.500 12l4.500-4.500 4.500 4.500M5 4h14");
pub const STRAYED: Drawing = Drawing::line("M4 17c5 0 5-9 10-9M14 8h6M17 5l3 3-3 3");
pub const EYE: Drawing = Drawing::line(
    "M2 12c2-4.500 5.500-7 10-7s8 2.500 10 7c-2 4.500-5.500 7-10 7s-8-2.500-10-7ZM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
);
pub const LAYOUT: Drawing =
    Drawing::full("M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-14a2 2 0 0 1-2-2v-14a2 2 0 0 1 2-2Z")
        .cut("M3 9h18M9 21v-12");
#[cfg(test)]
const ALL: &[Drawing] = &[
    OUTSIDE,
    SHOW,
    EARLY,
    LATE,
    NOTHING,
    LOCK,
    RELEASED,
    STRAYED,
    EYE,
    WRENCH,
    MONITOR,
    GAMEPAD,
    LAYOUT,
    LINK,
    HEART_LINE,
    BOOK,
    EYE_CLOSED,
    CHART,
    CALCULATOR,
    PIN,
    HEART,
    CLOCK,
    TROPHY,
    STAR,
    RETRY,
    SMART,
    MODS,
    TARGET,
    CIRCLE,
    SLIDER,
    SPINNER,
    CURSOR,
    METRONOME,
    UNDO,
    REDO,
    GRIP,
    GROUP,
    DOTS,
    DOWN,
    UP,
    HELP,
    TWITCH,
    CHAT,
    KEYBOARD,
    GEAR,
    BACK,
    FOLDER,
    BRUSH,
    CROSS,
    PENCIL,
    RINGS,
    WINDOW,
    WAND,
    BULB,
    PLAY,
    QUEUE,
    NOTE,
    TRASH,
    HOUSE,
    DOWNLOAD,
    SEARCH,
    BELL,
    USER,
    CHECK,
    PLUS,
    GLOBE,
    PAUSE,
    NEXT,
    PREVIOUS,
    SHUFFLE,
    LIST,
    SOUND,
    MUTE,
    WARNING,
    CIRCLED_ONE,
];

impl Drawing {
    /// Drawn with a round pen, two units wide.
    pub const fn line(path: &'static str) -> Self {
        Self {
            path,
            cut: "",
            full: false,
        }
    }
    /// The same, with its closed shapes filled.
    pub const fn full(path: &'static str) -> Self {
        Self {
            path,
            cut: "",
            full: true,
        }
    }
    /// The pen takes these strokes away.
    pub const fn cut(self, cut: &'static str) -> Self {
        Self { cut, ..self }
    }

    /// Centred on a point and turned by an angle in radians. Upright, it sits on
    /// whole pixels like the text.
    pub fn paint(self, p: &Painter, at: Pos2, size: f32, color: Color32, turn: f32) {
        let dpi = p.pixels_per_point();
        let grid = Grid::new(size * dpi);
        if !p.is_visible() || grid.side == 0 {
            return;
        }
        let picture = Engine::with(p.ctx(), |e| {
            e.picture(p.ctx(), (self, grid.side), || self.mask(&grid))
        });
        let Some(picture) = picture else { return };
        let size = vec2(picture.size[0] as f32, picture.size[1] as f32);
        let mut min = at.to_vec2() * dpi - size * 0.5;
        if turn == 0. {
            min = min.round();
        }
        let rect = Rect::from_min_size((min / dpi).to_pos2(), size / dpi);
        let mut mesh = Mesh::with_texture(picture.texture);
        mesh.add_rect_with_uv(rect, picture.uv, color);
        if turn != 0. {
            mesh.rotate(egui::emath::Rot2::from_angle(turn), rect.center());
        }
        p.add(egui::Shape::mesh(mesh));
    }

    /// Coverage of each pixel, with an empty border for turned drawings.
    fn mask(self, grid: &Grid) -> ([usize; 2], Vec<u8>) {
        let mut lines = strokes(self.path);
        let drawn = lines.len();
        lines.extend(strokes(self.cut));
        for q in lines.iter_mut().flat_map(|(line, _)| line) {
            *q = ((*q - Pos2::ZERO) * (grid.size / 24.)).to_pos2();
        }
        let fit = [0, 1].map(|axis| grid.fit(&lines, axis));
        let side = grid.side + 2 * grid.border();
        let render = |lines: &[(Vec<Pos2>, bool)], style: Style| {
            let commands = commands(lines, &fit, side as f32 * 0.5);
            let mut mask = Mask::new(commands.as_slice());
            mask.style(style).size(side, side).render().0
        };
        let mut pen = Stroke::new(grid.pen);
        let pen = *pen.join(Join::Round).cap(Cap::Round);
        let (lines, cuts) = lines.split_at(drawn);
        let mut pixels = render(lines, pen.into());
        if self.full {
            let closed: Vec<_> = lines
                .iter()
                .filter(|(_, closed)| *closed)
                .cloned()
                .collect();
            for (a, b) in pixels.iter_mut().zip(render(&closed, Fill::NonZero.into())) {
                *a = (*a).max(b);
            }
        }
        if !cuts.is_empty() {
            for (a, b) in pixels.iter_mut().zip(render(cuts, pen.into())) {
                *a = (*a).min(255 - b);
            }
        }
        ([side as usize; 2], pixels)
    }
}

fn commands(lines: &[(Vec<Pos2>, bool)], [x, y]: &[Fit; 2], center: f32) -> Vec<Command> {
    let mut commands = vec![];
    for (line, closed) in lines {
        for (i, q) in line.iter().enumerate() {
            let at = zeno::Vector::new(center + x.at(q.x), center + y.at(q.y));
            commands.push(if i == 0 {
                Command::MoveTo(at)
            } else {
                Command::LineTo(at)
            });
        }
        if *closed {
            commands.push(Command::Close);
        }
    }
    commands
}

/// Points of each stroke, and whether it is closed.
fn strokes(path: &'static str) -> Vec<(Vec<Pos2>, bool)> {
    let mut read = Reader(path);
    let mut lines: Vec<(Vec<Pos2>, bool)> = vec![];
    let (mut pen, mut start) = (Pos2::ZERO, Pos2::ZERO);
    let mut control = None;
    let mut command = 'M';
    while let Some(next) = read.command(command) {
        command = next;
        let base = if command.is_ascii_lowercase() {
            pen.to_vec2()
        } else {
            Vec2::ZERO
        };
        let previous = control.take();
        let kind = command.to_ascii_uppercase();
        if kind == 'M' {
            pen = read.point() + base;
            start = pen;
            lines.push((vec![pen], false));
            // Further pairs after a move are lines.
            command = if command == 'm' { 'l' } else { 'L' };
            continue;
        }
        // A closed stroke goes on from its start.
        if kind != 'Z' && lines.last().is_some_and(|(_, closed)| *closed) {
            lines.push((vec![pen], false));
        }
        let Some((line, closed)) = lines.last_mut() else {
            break;
        };
        match kind {
            'L' => pen = read.point() + base,
            'H' => pen.x = read.number() + base.x,
            'V' => pen.y = read.number() + base.y,
            'Z' => {
                pen = start;
                *closed = true;
                // Back at its start already, by a curve.
                if line.len() > 1 && line.last().is_some_and(|q| q.distance(start) < 0.001) {
                    line.pop();
                }
                continue;
            }
            'C' | 'S' => {
                let a = if kind == 'C' {
                    read.point() + base
                } else {
                    previous.map_or(pen, |c| pen + (pen - c))
                };
                let b = read.point() + base;
                let end = read.point() + base;
                let from = pen;
                line.extend((1..STEPS).map(|i| {
                    let t = i as f32 / STEPS as f32;
                    let s = 1. - t;
                    (from.to_vec2() * s * s * s
                        + a.to_vec2() * 3. * s * s * t
                        + b.to_vec2() * 3. * s * t * t
                        + end.to_vec2() * t * t * t)
                        .to_pos2()
                }));
                control = Some(b);
                pen = end;
            }
            'A' => {
                let radius = read.point().to_vec2();
                let _rotation = read.number();
                let (large, sweep) = (read.flag(), read.flag());
                let end = read.point() + base;
                arc(line, pen, end, radius, large, sweep);
                pen = end;
            }
            _ => break,
        }
        line.push(pen);
    }
    lines.retain(|(line, _)| line.len() > 1);
    lines
}

const STEPS: usize = 10;

/// The pixels of a drawing. Straight strokes are moved onto whole pixels, on both
/// sides of the middle alike, and what is between them follows.
struct Grid {
    size: f32,
    /// In whole pixels, with its middle where strokes can sit.
    side: u32,
    /// Width of the pen.
    pen: f32,
}

impl Grid {
    fn new(size: f32) -> Self {
        let size = (size.clamp(0., 400.) * 2.).round() * 0.5;
        let pen = (size / 12.).round().max(1.);
        // An odd pen is centred on a pixel, an even one between two.
        let odd = pen as u32 % 2;
        let side = ((size as u32 + 1 - odd) / 2) * 2 + odd;
        Self {
            size,
            side: if size < 1. { 0 } else { side },
            pen,
        }
    }
    fn border(&self) -> u32 {
        (self.pen * 0.5).ceil() as u32 + 1
    }

    /// Along one axis, where each coordinate goes from the middle.
    fn fit(&self, lines: &[(Vec<Pos2>, bool)], axis: usize) -> Fit {
        let half = self.size * 0.5;
        let mut keys: Vec<f32> = vec![];
        for (line, closed) in lines {
            let ends = line.iter().map(|q| q[axis]);
            keys.extend(ends.clone().reduce(f32::min));
            keys.extend(ends.reduce(f32::max));
            let back = closed.then(|| (line[line.len() - 1], line[0]));
            let sides = line.windows(2).map(|w| (w[0], w[1])).chain(back);
            for (a, b) in sides {
                let (off, along) = ((a[axis] - b[axis]).abs(), (a[1 - axis] - b[1 - axis]).abs());
                if off < 0.02 && along > 0.08 * self.size {
                    keys.push(a[axis]);
                }
            }
        }
        // From the middle to each side: the first of close neighbours decides.
        keys.sort_by(|a, b| (a - half).abs().total_cmp(&(b - half).abs()));
        let mut stops: Vec<(f32, f32)> = vec![];
        for key in keys {
            // Halves go out on both sides, whatever the last digits say.
            let away = (key - half).abs();
            if stops.iter().all(|(from, _)| (from - key).abs() > 0.4) {
                stops.push((key, (away + 0.01).round().copysign(key - half)));
            }
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        Fit(stops)
    }
}

/// Coordinates before and after, in order.
struct Fit(Vec<(f32, f32)>);
impl Fit {
    fn at(&self, value: f32) -> f32 {
        let after = self.0.partition_point(|(from, _)| *from <= value);
        match (after.checked_sub(1).map(|i| self.0[i]), self.0.get(after)) {
            (Some((a, x)), Some(&(b, y))) => x + (value - a) / (b - a) * (y - x),
            (Some((a, x)), None) | (None, Some(&(a, x))) => x + value - a,
            (None, None) => value,
        }
    }
}

/// Points between two ends of an upright ellipse, both ends excluded.
fn arc(line: &mut Vec<Pos2>, from: Pos2, to: Pos2, radius: Vec2, large: bool, sweep: bool) {
    // On a unit circle, the centre is on the bisector of both ends.
    let (a, b) = (from.to_vec2() / radius, to.to_vec2() / radius);
    let half = (b - a) * 0.5;
    let away = (1. / half.length_sq() - 1.).max(0.).sqrt();
    let side = if large == sweep { 1. } else { -1. };
    let center = (a + b) * 0.5 + vec2(half.y, -half.x) * away * side;
    let first = (a - center).angle();
    let mut turn = (b - center).angle() - first;
    let full = std::f32::consts::TAU;
    if sweep && turn < 0. {
        turn += full;
    } else if !sweep && turn > 0. {
        turn -= full;
    }
    // Even, so that half a circle reaches its far side.
    let steps = (turn.abs() * STEPS as f32 / 3.2).ceil() as usize * 2;
    line.extend((1..steps).map(|i| {
        let angle = first + turn * i as f32 / steps as f32;
        ((center + Vec2::angled(angle)) * radius).to_pos2()
    }));
}

/// Numbers may touch: "1-1.5.5" holds three.
struct Reader(&'static str);
impl Reader {
    fn skip(&mut self) {
        self.0 = self.0.trim_start_matches([' ', ',']);
    }
    /// The written command, or the last one again when a number follows.
    fn command(&mut self, last: char) -> Option<char> {
        self.skip();
        let next = self.0.chars().next()?;
        if next.is_ascii_alphabetic() {
            self.0 = &self.0[1..];
            Some(next)
        } else {
            Some(last)
        }
    }
    fn number(&mut self) -> f32 {
        self.skip();
        let mut dot = false;
        let end = self
            .0
            .char_indices()
            .find(|&(i, c)| match c {
                '-' => i > 0,
                '.' => std::mem::replace(&mut dot, true),
                _ => !c.is_ascii_digit(),
            })
            .map_or(self.0.len(), |(i, _)| i);
        let (value, rest) = self.0.split_at(end);
        self.0 = rest;
        value.parse().unwrap_or(0.)
    }
    fn flag(&mut self) -> bool {
        self.skip();
        let (value, rest) = self.0.split_at(self.0.len().min(1));
        self.0 = rest;
        value == "1"
    }
    fn point(&mut self) -> Pos2 {
        pos2(self.number(), self.number())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 0.02
    }

    #[test]
    fn straight_commands_follow_the_pen() {
        let lines = strokes("M3 6h6.500l2 2.500H21V19H3Z");
        let want = [
            (3., 6.),
            (9.5, 6.),
            (11.5, 8.5),
            (21., 8.5),
            (21., 19.),
            (3., 19.),
        ];
        assert_eq!(lines, [(want.map(|(x, y)| pos2(x, y)).to_vec(), true)]);
    }

    #[test]
    fn numbers_may_touch_and_moves_repeat_as_lines() {
        let lines = strokes("M6 6l12 12M18 6 6 18m1-1.5.5.5");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].0, [pos2(18., 6.), pos2(6., 18.)]);
        assert_eq!(lines[2].0, [pos2(7., 16.5), pos2(7.5, 17.)]);
    }

    #[test]
    fn arcs_stay_on_their_circle_and_close_it() {
        let lines = strokes("M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16Z");
        let c = pos2(12., 12.);
        assert!(lines[0].0.len() > 16 && lines[0].1);
        assert!(lines[0].0.iter().all(|p| (p.distance(c) - 8.).abs() < 0.02));
        // Both halves: the drawing reaches the left and the right side.
        for x in [4., 20.] {
            assert!(lines[0].0.iter().any(|p| p.distance(pos2(x, 12.)) < 0.8));
        }
    }

    #[test]
    fn curves_end_where_written() {
        let lines = strokes("M20 4 10 14M10 14c-3 0-4 2-4 4s-1.500 2-2.500 2");
        assert!(near(*lines[1].0.last().unwrap(), pos2(3.5, 20.)));
        assert!(lines[1].0.iter().any(|&p| near(p, pos2(6., 18.))));
    }

    #[test]
    fn every_bundled_drawing_stays_in_its_square() {
        for drawing in ALL {
            let mut lines = strokes(drawing.path);
            assert!(!lines.is_empty(), "{drawing:?}");
            lines.extend(strokes(drawing.cut));
            // The pen goes one unit further.
            let side = 1. ..=23.;
            for p in lines.iter().flat_map(|(line, _)| line) {
                assert!(
                    side.contains(&p.x) && side.contains(&p.y),
                    "{drawing:?} {p:?}"
                );
            }
        }
    }

    /// Rows of the picture at this size.
    fn rows(drawing: Drawing, size: f32) -> Vec<Vec<u8>> {
        let ([width, _], pixels) = drawing.mask(&Grid::new(size));
        pixels.chunks(width).map(<[u8]>::to_vec).collect()
    }

    #[test]
    fn straight_strokes_fill_whole_pixels_at_any_size() {
        let line = Drawing::line("M4 5.5H20V18H4Z");
        let full = Drawing::full("M4 5.5H20V18H4Z").cut("M8 18V8h8v10");
        for drawing in [line, full] {
            for size in 12..70 {
                let rows = rows(drawing, size as f32 * 0.5 + 6.);
                let middle = rows.len() / 2;
                let across = rows[middle].iter().copied();
                let down = rows.iter().map(|row| row[middle]);
                for c in across.chain(down) {
                    assert!(c == 0 || c == 255, "{c} at {size}");
                }
            }
        }
    }

    #[test]
    fn both_sides_stay_alike() {
        let ring = Drawing::line("M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 8v8M7 12h10");
        for size in [15., 19., 20., 21., 26.7, 40.] {
            let rows = rows(ring, size);
            for row in &rows {
                for (a, b) in row.iter().zip(row.iter().rev()) {
                    assert!(a.abs_diff(*b) < 24, "{a} {b} at {size}");
                }
            }
        }
    }

    #[test]
    fn a_circle_stays_round() {
        let ring = Drawing::line("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18");
        for size in 24..80 {
            let rows = rows(ring, size as f32 * 0.5);
            for (y, row) in rows.iter().enumerate() {
                for (x, c) in row.iter().enumerate() {
                    assert!(c.abs_diff(rows[x][y]) < 24, "{x} {y} at {size}");
                }
            }
        }
    }

    #[test]
    fn a_drawing_is_painted_once_on_whole_pixels() {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.viewports
            .entry(raw.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(1.25);
        let output = ctx.run(raw, |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            GEAR.paint(&p, pos2(33.3, 41.7), 20., Color32::WHITE, 0.);
        });
        assert_eq!(output.shapes.len(), 1);
        let egui::Shape::Mesh(mesh) = &output.shapes[0].shape else {
            panic!("{:?}", output.shapes[0].shape);
        };
        for v in &mesh.vertices {
            let at = v.pos.to_vec2() * 1.25;
            assert!((at - at.round()).length() < 0.01, "{at:?}");
        }
    }
}
