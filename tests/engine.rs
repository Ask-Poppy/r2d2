use r2d2_audio::{Config, Contour, Creature, Engine, Error, Knot, MAX_KNOTS, Mood};

#[test]
fn memory_footprint_stays_lean() {
    assert!(
        core::mem::size_of::<Engine>() <= 600,
        "Engine grew to {} B",
        core::mem::size_of::<Engine>()
    );
    assert!(
        core::mem::size_of::<Creature>() <= 800,
        "Creature grew to {} B",
        core::mem::size_of::<Creature>()
    );
}

#[test]
fn unmodulated_oscillator_has_the_requested_frequency() {
    for rate in [44100, 48000] {
        let mut contour = Contour::new();
        contour.vibrato_depth = 0.;
        contour.pulse_depth = 0.;
        contour.push(Knot::new(0., 1000., 1., 1., 0.)).unwrap();
        contour.push(Knot::new(300., 1000., 1., 1., 0.)).unwrap();
        let mut engine = Engine::new(
            contour,
            Config {
                sample_rate: rate,
                character: 0.,
                ..Config::default()
            },
        )
        .unwrap();
        let mut pcm = vec![0; engine.total_samples()];
        engine.fill(&mut pcm);
        let steady = &pcm[rate as usize / 10..rate as usize / 5];
        let crossings = steady.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count();
        assert!(
            (99..=101).contains(&crossings),
            "1 kHz must have 100 cycles in 100 ms, got {crossings}"
        );
        let mean = steady.iter().map(|&v| i64::from(v)).sum::<i64>() / steady.len() as i64;
        assert!(mean.abs() < 20, "steady sine should have negligible DC");
    }
}

fn render(mood: Mood, config: Config, block_size: usize) -> Vec<i16> {
    let mut engine = Engine::new(Contour::for_mood(mood, config.seed), config).unwrap();
    let expected = engine.total_samples();
    let mut output = Vec::new();
    let mut block = vec![123; block_size];
    loop {
        let n = engine.fill(&mut block);
        assert!(block[n..].iter().all(|&v| v == 0));
        output.extend_from_slice(&block[..n]);
        if n == 0 {
            break;
        }
    }
    assert_eq!(output.len(), expected);
    assert!(engine.is_finished());
    output
}

#[test]
fn streaming_is_independent_of_dma_chunk_boundaries() {
    for mood in Mood::ALL {
        let reference = render(mood, Config::default(), 512);
        for size in [1, 127, 2046] {
            assert_eq!(reference, render(mood, Config::default(), size));
        }
    }
}

#[test]
fn every_preset_is_bounded_nonempty_and_has_silent_endpoints() {
    for rate in [44100, 48000] {
        for seed in [0, 1, 42, u32::MAX] {
            for mood in Mood::ALL {
                let config = Config {
                    sample_rate: rate,
                    seed,
                    ..Config::default()
                };
                let pcm = render(mood, config, 512);
                assert_eq!(pcm[0], 0);
                assert_eq!(*pcm.last().unwrap(), 0);
                assert!(pcm.iter().any(|&v| v.unsigned_abs() > 1000));
                assert!(pcm.iter().all(|&v| v.unsigned_abs() < 27300));
                assert!(
                    pcm.windows(2)
                        .all(|v| (i32::from(v[1]) - i32::from(v[0])).abs() < 20000)
                );
            }
        }
    }
}

#[test]
fn seed_varies_performance_reproducibly() {
    let a = render(Mood::Happy, Config::default(), 512);
    let b = render(
        Mood::Happy,
        Config {
            seed: 42,
            ..Config::default()
        },
        512,
    );
    assert_ne!(a, b);
    assert_eq!(a, render(Mood::Happy, Config::default(), 512));
}

#[test]
fn settings_reject_nonfinite_out_of_range_and_unsupported_rates() {
    let valid_contour = Contour::for_mood(Mood::Ready, 1);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 3.0] {
        for config in [
            Config {
                pitch: value,
                ..Config::default()
            },
            Config {
                speed: value,
                ..Config::default()
            },
            Config {
                character: value,
                ..Config::default()
            },
            Config {
                gain: value,
                ..Config::default()
            },
            Config {
                warble: value,
                ..Config::default()
            },
        ] {
            assert!(matches!(
                Engine::new(valid_contour, config),
                Err(Error::InvalidParameter)
            ));
        }
    }
    assert!(
        Engine::new(
            valid_contour,
            Config {
                sample_rate: 0,
                ..Config::default()
            }
        )
        .is_err()
    );
    let mut c = Contour::new();
    assert_eq!(
        c.push(Knot::new(0., f32::NAN, 1., 0.5, 5.)),
        Err(Error::InvalidParameter)
    );
    assert_eq!(
        c.push(Knot::new(0., 5000., 1., 0.5, 5.)),
        Err(Error::InvalidParameter)
    );
}

#[test]
fn capacity_and_empty_buffer_are_well_defined() {
    let mut engine = Engine::empty();
    let mut block = [123; 32];
    assert_eq!(engine.fill(&mut block), 0);
    assert_eq!(block, [0; 32]);

    let mut c = Contour::new();
    for i in 0..MAX_KNOTS {
        c.push(Knot::new(i as f32 * 50., 400., 0.8, 0.5, 8.))
            .unwrap();
    }
    assert_eq!(
        c.push(Knot::new(2000., 400., 0., 0.5, 8.)),
        Err(Error::PhraseFull)
    );
    let mut engine = Engine::new(c, Config::default()).unwrap();
    assert_eq!(engine.fill(&mut []), 0);
    assert!(!engine.is_finished());
}

#[test]
fn controls_change_sound_and_speed_preserves_expected_duration() {
    let baseline = render(Mood::Curious, Config::default(), 512);
    for config in [
        Config {
            pitch: 1.5,
            ..Config::default()
        },
        Config {
            character: 0.,
            ..Config::default()
        },
        Config {
            warble: 2.,
            ..Config::default()
        },
    ] {
        let changed = render(Mood::Curious, config, 512);
        assert_eq!(baseline.len(), changed.len());
        assert_ne!(baseline, changed);
    }
    let fast = render(
        Mood::Curious,
        Config {
            speed: 2.,
            ..Config::default()
        },
        512,
    );
    assert!((baseline.len() as isize - fast.len() as isize * 2).abs() <= 16);
    let muted = render(
        Mood::Curious,
        Config {
            gain: 0.,
            ..Config::default()
        },
        512,
    );
    assert!(muted.iter().all(|&s| s == 0));
}
