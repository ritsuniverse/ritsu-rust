use super::*;
use ritsu_contracts::{Settings, Stats, interface::Placement};

#[test]
fn switching_layouts_preserves_playback_filters_and_mods_even_when_hidden() {
    let ctx = Context::default();
    let mut client = Client {
        search: "mixed".into(),
        ..Client::default()
    };
    client.song.mods = 16;
    client.song.details = true;
    let map = MapInfo {
        catalogue: Default::default(),
        source: String::new(),
        difficulty: None,
        favorite: false,
        title: "First".into(),
        artist: "Ritsu".into(),
        version: "Mixed".into(),
        creator: "Fixture".into(),
        duration_ms: 5000.,
        count: 3,
        best: 123,
    };
    let maps = [
        MapInfo {
            version: "Easy".into(),
            ..map.clone()
        },
        map,
    ];
    let mut settings = Settings::default();
    let mut generation = None;
    for name in ["Lazer", "Stable", "Hidden", "Lazer"] {
        if name == "Hidden" {
            assert!(settings.interface.create(name));
            for slot in Slot::ALL {
                assert!(settings.interface.set_placement(
                    slot,
                    Placement {
                        visible: false,
                        ..Default::default()
                    }
                ));
            }
        } else {
            assert!(settings.interface.select(name));
        }
        let view = View {
            retries: 0,
            failure_progress: None,
            screen: Screen::Select,
            settings: &settings,
            maps: &maps,
            selected: 1,
            library_revision: 1,
            cover: None,
            lazer_detected: &[],
            lazer_linked: None,
            lazer_busy: false,
            stats: &Stats::default(),
            replay: false,
            can_replay: false,
            replay_speed: 1.,
            replay_duration_ms: 0.,
            mods: 16,
            error: None,
            time_ms: 0.,
            first_hit_ms: 0.,
            preempt_ms: 0.,
            radius: 0.,
            cursor: [0., 0.],
            objects: &[],
            last_hit: None,
            timing: &[],
            windows: [0.; 3],
            hits: &[],
            spinner_progress: 0.,
            spinner_angle: 0.,
            spinner_rpm: 0.,
            health: 1.,
            break_progress: 0.,
            failed: false,
            keys: 0,
            pressed: false,
            tracking: false,
        };
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 768.))),
            ..Default::default()
        };
        if name == "Hidden" {
            input.events.push(egui::Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
        }
        let _ = ctx.run(input, |ctx| {
            let action = client.show(ctx, &view);
            if name == "Hidden" {
                assert!(matches!(action, Action::Play));
            } else {
                assert!(matches!(action, Action::None));
            }
        });
        assert_eq!(client.search_index.matches, [1]);
        assert_eq!(client.search, "mixed");
        assert_eq!(
            *generation.get_or_insert(client.search_index.generation()),
            client.search_index.generation()
        );
        assert_eq!(client.song.mods, 16);
        assert_eq!(client.song.last, Some(1));
        assert!(client.song.details);
        assert!(client.preview_enabled());
    }
}
