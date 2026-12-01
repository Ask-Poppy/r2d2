use r2d2_audio::{
    CUES, Creature, CuePatch, Event, HapticKind, Macro, Modifier, PatchEngine, Personality,
    SyncKind, TutorCue, VisualKind, lookup_cue_patch, validate_cue_bank,
};

fn render_patch(
    patch: CuePatch,
    macros: Option<Macro>,
    modifier: Modifier,
    rate: u32,
    seed: u32,
    chunk: usize,
) -> Vec<i16> {
    let mut pe = PatchEngine::new(patch, macros, modifier, rate, seed).unwrap();
    let expected = pe.total_samples();
    let mut out = Vec::with_capacity(expected);
    let mut buf = vec![777i16; chunk];
    loop {
        let n = pe.fill(&mut buf);
        assert!(buf[n..].iter().all(|&s| s == 0));
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    assert_eq!(out.len(), expected);
    assert!(pe.is_finished());
    out
}

#[test]
fn all_tutor_cues_are_chunk_invariant_bounded_and_click_free() {
    assert_eq!(TutorCue::ALL.len(), 6);
    for cue in TutorCue::ALL {
        for rate in [44_100, 48_000] {
            let m = cue.default_modifier();
            let ref_pcm = render_patch(cue.patch(), None, m, rate, 2, 512);
            assert_eq!(ref_pcm, render_patch(cue.patch(), None, m, rate, 2, 1));
            assert_eq!(ref_pcm, render_patch(cue.patch(), None, m, rate, 2, 63));
            assert_eq!(ref_pcm[0], 0, "{cue:?} non-zero start");
            assert_eq!(*ref_pcm.last().unwrap(), 0, "{cue:?} non-zero end");
            assert!(
                ref_pcm.iter().any(|&v| v.unsigned_abs() > 2000),
                "{cue:?} too quiet"
            );
            assert!(
                ref_pcm.iter().all(|&v| v.unsigned_abs() <= 32120),
                "{cue:?} clipped"
            );
        }
    }
}

#[test]
fn macro_knobs_and_modifiers_stay_safe_across_corners() {
    for cue in [
        TutorCue::StepDone,
        TutorCue::HintNudge,
        TutorCue::TryAgain,
        TutorCue::Solved,
    ] {
        for mat in [0.0, 0.5, 1.0] {
            for bounce in [0.0, 0.5, 1.0] {
                let pcm = render_patch(
                    cue.patch(),
                    Some(Macro {
                        material: mat,
                        bounce,
                    }),
                    Modifier {
                        semitones: 7,
                        focus: false,
                        anticipate: true,
                    },
                    48_000,
                    7,
                    256,
                );
                assert_eq!((pcm[0], *pcm.last().unwrap()), (0, 0));
                assert!(pcm.iter().all(|&v| v.unsigned_abs() <= 32120));
            }
        }

        let tight = render_patch(
            cue.patch(),
            Some(Macro {
                material: 0.5,
                bounce: 0.0,
            }),
            Modifier::NONE,
            48_000,
            1,
            512,
        );
        let bouncy = render_patch(
            cue.patch(),
            Some(Macro {
                material: 0.5,
                bounce: 1.0,
            }),
            Modifier::NONE,
            48_000,
            1,
            512,
        );
        assert!(bouncy.len() > tight.len());

        let normal = render_patch(cue.patch(), None, Modifier::NONE, 48_000, 1, 512);
        let focused = render_patch(
            cue.patch(),
            None,
            Modifier {
                semitones: 0,
                focus: true,
                anticipate: false,
            },
            48_000,
            1,
            512,
        );
        let energy = |s: &[i16]| s.iter().map(|&v| (v as f64).powi(2)).sum::<f64>();
        assert!(energy(&focused) < energy(&normal));

        let ant = PatchEngine::new(
            cue.patch(),
            None,
            Modifier {
                semitones: 0,
                focus: false,
                anticipate: true,
            },
            48_000,
            1,
        )
        .unwrap();
        assert!(ant.impact_sample() > 900);
    }
}

#[test]
fn embedded_poppy_cues_bank_validates_and_rejects_bad_specs() {
    let count = validate_cue_bank(CUES).unwrap();
    assert_eq!(count, 6);
    for cue in TutorCue::ALL {
        let from_bank = lookup_cue_patch(CUES, cue.name()).unwrap();
        assert_eq!(from_bank.knots(), cue.patch().knots());
        let contour = from_bank.into_contour(1, cue.default_modifier()).unwrap();
        assert_eq!(contour.knots().len(), from_bank.knots().len());
        let mut eng = r2d2_audio::Engine::new(contour, r2d2_audio::Config::default()).unwrap();
        let mut buf = [0i16; 256];
        let mut total = 0;
        while !eng.is_finished() {
            total += eng.fill(&mut buf);
        }
        assert!(total > 100);
    }
    for bad in [
        "broken_no_colon",
        ": 0 400 0, 50 400 0",
        "bad-model: laser 700 40",
        "bad-hz: 0 99999 0, 40 400 0",
        "bad-order: 50 400 0, 20 400 0",
        "bad-arity: 0 400 0 0.5 0.1, 40 400 0",
    ] {
        assert!(validate_cue_bank(bad).is_err(), "accepted bad spec: {bad}");
    }
}

#[test]
fn creature_mixes_overlapping_voice_and_cues_chunk_invariantly() {
    let run = |block_size: usize, with_cues: bool| {
        let mut c = Creature::new(19, Personality::default(), 48_000).unwrap();
        c.event(Event::Thinking, 0);
        let mut out = Vec::new();
        let mut buf = vec![0i16; block_size];
        while out.len() < 4096 {
            let want = block_size.min(4096 - out.len());
            let n = c.fill(&mut buf[..want]);
            out.extend_from_slice(&buf[..n]);
        }
        if with_cues {
            c.tutor_cue(TutorCue::StepDone, 85);
            c.tutor_cue(TutorCue::HintNudge, 85);
        }
        while out.len() < 16_384 {
            let want = block_size.min(16_384 - out.len());
            let n = c.fill(&mut buf[..want]);
            out.extend_from_slice(&buf[..n]);
        }
        out
    };

    let voice_only = run(512, false);
    let mixed_512 = run(512, true);
    let mixed_37 = run(37, true);
    assert_eq!(
        mixed_512, mixed_37,
        "polyphonic mix must be DMA-chunk invariant"
    );
    assert_ne!(
        mixed_512, voice_only,
        "cues must layer onto active thinking voice"
    );
    assert!(mixed_512.iter().all(|&s| s.unsigned_abs() <= 32120));
}

#[test]
fn calm_tutor_cues_emit_sample_aligned_sync_events() {
    let mut c = Creature::new(11, Personality::default(), 48_000).unwrap();
    c.tutor_cue(TutorCue::Solved, 1000);
    let mut saw_chime = false;
    let mut saw_smile_delayed = false;
    while let Some(ev) = c.poll_sync() {
        match ev.kind {
            SyncKind::Haptic(HapticKind::WarmChime) if ev.sample_offset > 900 => saw_chime = true,
            SyncKind::Visual(VisualKind::WarmSmile) if ev.sample_offset > 900 => {
                saw_smile_delayed = true
            }
            _ => {}
        }
    }
    assert!(saw_chime && saw_smile_delayed);

    c.tutor_cue(TutorCue::TryAgain, 2500);
    let mut saw_wiggle = false;
    while let Some(ev) = c.poll_sync() {
        if ev.kind == SyncKind::Visual(VisualKind::GentleWiggle) {
            saw_wiggle = true;
        }
    }
    assert!(saw_wiggle);
}

fn write_mono_wav(path: &std::path::Path, rate: u32, samples: &[i16]) {
    let data_bytes = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + samples.len() * 2);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&rate.to_le_bytes());
    buf.extend_from_slice(&(rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, buf).unwrap();
}

#[test]
fn vocal_micro_cue_capture_extracts_single_and_two_syllable_hums() {
    for cue in TutorCue::ALL {
        let formatted = cue.patch().to_string();
        let reparsed = CuePatch::parse_spec(&formatted).unwrap();
        assert_eq!(reparsed.knots().len(), cue.patch().knots().len());
    }

    let dir = std::env::temp_dir().join(format!("r2d2_cap_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rate = 48_000u32;

    // 1. Two-syllable rising nod ("m-hm" with silent pause between 120 ms and 170 ms).
    let mut two_pcm = vec![0i16; rate as usize / 2];
    let mut ph = 0.0f64;
    for &(s_ms, dur_ms, hz) in &[(30usize, 85usize, 260.0f64), (165usize, 95usize, 340.0f64)] {
        for k in 0..(dur_ms * 48) {
            let u = k as f64 / (dur_ms * 48) as f64;
            let win = (std::f64::consts::PI * u).sin();
            ph += hz / rate as f64;
            two_pcm[s_ms * 48 + k] =
                (win * 16_000.0 * (2.0 * std::f64::consts::PI * ph).sin()) as i16;
        }
    }
    let two_in = dir.join("two_in.wav");
    let two_out = dir.join("two_out.wav");
    let two_spec = dir.join("two_spec.json");
    write_mono_wav(&two_in, rate, &two_pcm);

    let st = std::process::Command::new(env!("CARGO_BIN_EXE_r2d2"))
        .args([
            "capture",
            two_in.to_str().unwrap(),
            two_out.to_str().unwrap(),
            "--spec",
            two_spec.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(st.success(), "two-syllable vocal capture failed");
    let two_json = std::fs::read_to_string(&two_spec).unwrap();
    let spec_line = two_json
        .lines()
        .find(|l| l.contains("\"spec\":"))
        .unwrap()
        .split('"')
        .nth(3)
        .unwrap();
    let two_patch = CuePatch::parse_spec(spec_line).unwrap();
    assert_eq!(
        two_patch.knots().len(),
        6,
        "two syllables should form 6 landmarks with silent gap"
    );
    assert_eq!(two_patch.knots()[2].pressure, 0.0);
    assert_eq!(two_patch.knots()[3].pressure, 0.0);
    assert!(two_patch.knots()[4].hz > two_patch.knots()[1].hz);

    // 2. Single rising hum (200 ms chirp 220 -> 370 Hz).
    let mut hum_pcm = vec![0i16; rate as usize / 2];
    ph = 0.0;
    for k in 0..(200 * 48) {
        let u = k as f64 / (200.0 * 48.0);
        let hz = 220.0 + 150.0 * u;
        let win = (std::f64::consts::PI * u).sin();
        ph += hz / rate as f64;
        hum_pcm[40 * 48 + k] = (win * 16_000.0 * (2.0 * std::f64::consts::PI * ph).sin()) as i16;
    }
    let hum_in = dir.join("hum_in.wav");
    let hum_out = dir.join("hum_out.wav");
    let hum_spec = dir.join("hum_spec.json");
    write_mono_wav(&hum_in, rate, &hum_pcm);

    let st2 = std::process::Command::new(env!("CARGO_BIN_EXE_r2d2"))
        .args([
            "capture",
            hum_in.to_str().unwrap(),
            hum_out.to_str().unwrap(),
            "--spec",
            hum_spec.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(st2.success(), "single vocal capture failed");
    let hum_json = std::fs::read_to_string(&hum_spec).unwrap();
    let hum_line = hum_json
        .lines()
        .find(|l| l.contains("\"spec\":"))
        .unwrap()
        .split('"')
        .nth(3)
        .unwrap();
    let hum_patch = CuePatch::parse_spec(hum_line).unwrap();
    let ks = hum_patch.knots();
    assert!(ks.last().unwrap().hz > ks[0].hz);

    let _ = std::fs::remove_dir_all(&dir);
}
