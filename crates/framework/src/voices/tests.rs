use super::*;

/// How strong one note is in a sound.
fn strength(samples: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0., 0.);
    for (i, v) in samples.iter().enumerate() {
        let (sin, cos) = (TAU * hz * i as f32 / RATE as f32).sin_cos();
        re += v * cos;
        im += v * sin;
    }
    re.hypot(im)
}

#[test]
fn every_sound_is_clean() {
    for cue in Cue::ALL {
        let samples = make(cue);
        let peak = samples.iter().fold(0_f32, |a, v| a.max(v.abs()));
        assert!(peak.is_finite() && peak <= PEAK + 1e-3, "{cue:?} {peak}");
        let limit = match cue {
            Cue::Welcome => 2.4,
            Cue::Perfect | Cue::Great | Cue::Fair | Cue::Poor => 2.1,
            // The window closes a second and a half after the choice.
            _ => 1.5,
        };
        let seconds = samples.len() as f32 / RATE as f32;
        assert!(seconds < limit, "{cue:?} lasts {seconds}");
        // Nothing that clicks at either end, no offset that would thump.
        assert!(samples[0].abs() < 0.02, "{cue:?} {}", samples[0]);
        assert!(samples.last().unwrap().abs() < 1e-3, "{cue:?}");
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(mean.abs() < 5e-3, "{cue:?} {mean}");
    }
}

#[test]
fn what_is_heard_often_is_quieter() {
    let db = |cue| 20. * loudness(&make(cue)).log10();
    for often in [
        Cue::Hover,
        Cue::HoverButton,
        Cue::Tap,
        Cue::Letter,
        Cue::Tick,
    ] {
        assert!(
            (-30. ..-19.).contains(&db(often)),
            "{often:?} {}",
            db(often)
        );
    }
    for rare in [Cue::Start, Cue::Logo, Cue::Taiko, Cue::Done] {
        assert!((-19. ..-10.).contains(&db(rare)), "{rare:?} {}", db(rare));
    }
}

#[test]
fn no_two_sounds_are_the_same_and_making_them_never_changes() {
    let all: Vec<_> = Cue::ALL.map(make).to_vec();
    for (i, one) in all.iter().enumerate() {
        assert_eq!(*one, make(Cue::ALL[i]));
        assert!(all[..i].iter().all(|other| other != one));
    }
}

#[test]
fn on_rises_and_off_falls() {
    let ends = |cue| {
        let samples = make(cue);
        let start = &samples[..RATE as usize * 45 / 1000];
        let end = &samples[RATE as usize * 80 / 1000..];
        [start, end].map(|part| strength(part, step(8)) > strength(part, step(6)))
    };
    assert_eq!(ends(Cue::On), [false, true]);
    assert_eq!(ends(Cue::Off), [true, false]);
}

#[test]
fn a_ringing_sound_leaves_without_a_click() {
    let stop = Arc::new(AtomicBool::new(false));
    let mut sound = Stopped {
        inner: buffer(vec![1.; RATE as usize]),
        stop: stop.clone(),
        left: None,
    };
    assert!(sound.by_ref().take(100).all(|v| v == 1.));
    stop.store(true, Relaxed);
    let rest: Vec<_> = sound.collect();
    assert_eq!(rest.len(), STOP as usize);
    assert!(rest.windows(2).all(|p| p[0] - p[1] < 0.01));
    assert!(*rest.last().unwrap() == 0.);
}

#[test]
fn the_speakers_get_the_pitch_and_the_volume_asked_for() {
    let heard = |pitch, volume, effects| {
        let mut mix = Mix::default();
        mix.set_levels(Levels {
            effects,
            ..Default::default()
        });
        let (speakers, out) = rodio::mixer::mixer(
            ChannelCount::new(2).unwrap(),
            SampleRate::new(RATE).unwrap(),
        );
        let said = ui::cue::Said {
            cue: Cue::Tab,
            pitch,
            volume,
        };
        speakers.add(voiced(&buffer(make(Cue::Tab)), said, &mix));
        out.step_by(2).take(9600).collect::<Vec<_>>()
    };
    let usual = heard(1., 1., 1.);
    assert!(strength(&usual, step(7)) > 5. * strength(&usual, 1.5 * step(7)));
    let high = heard(1.5, 1., 1.);
    assert!(strength(&high, 1.5 * step(7)) > 5. * strength(&high, step(7)));
    assert!(
        heard(1., 1., 0.).iter().all(|v| *v == 0.),
        "effects at zero"
    );
    assert!(loudness(&heard(1., 0.3, 1.)) < loudness(&usual));
}

/// Writes every sound to a folder, to listen to them one by one.
#[test]
#[ignore = "writes files: RITSU_SOUNDS=<folder>"]
fn write_every_sound() {
    let Some(dir) = std::env::var_os("RITSU_SOUNDS").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for cue in Cue::ALL {
        let samples = make(cue);
        let bytes = samples.len() as u32 * 2;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(RATE.to_le_bytes());
        wav.extend((RATE * 2).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(bytes.to_le_bytes());
        for value in samples {
            wav.extend(((value * 32767.) as i16).to_le_bytes());
        }
        std::fs::write(dir.join(format!("{cue:?}.wav")), wav).unwrap();
    }
}

#[test]
fn a_better_play_sounds_better() {
    let db = |cue| 20. * loudness(&make(cue)).log10();
    let ends = [Cue::Perfect, Cue::Great, Cue::Fair, Cue::Poor].map(db);
    assert!(ends.windows(2).all(|two| two[0] > two[1]), "{ends:?}");
}

#[test]
fn a_miss_is_short_clean_and_clearer_than_a_hit() {
    let miss: Vec<f32> = miss().collect();
    assert!(miss.len() < RATE as usize / 4);
    assert!(miss[0].abs() < 0.02 && miss.last().unwrap().abs() < 1e-3);
    assert!(miss.iter().all(|v| v.abs() <= PEAK + 1e-3));
    let hit: Vec<f32> = sounds::stock(0).collect();
    assert!(loudness(&miss) > loudness(&hit));
    // It does not fall like the one it replaces: its note stays.
    let (start, end) = miss.split_at(RATE as usize * 40 / 1000);
    for part in [start, &end[..RATE as usize * 40 / 1000]] {
        assert!(strength(part, step(-5)) > strength(part, 0.75 * step(-5)));
    }
}

#[test]
fn a_skin_without_its_own_miss_gets_the_one_of_ritsu() {
    let mut audio = Audio::default();
    let place = Path::new("skin/combobreak");
    audio.prepare_break_fallback(place);
    let ready: Vec<f32> = audio.samples[place].clone().collect();
    assert_eq!(ready, miss().collect::<Vec<_>>());
}
