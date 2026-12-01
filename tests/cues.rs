use r2d2_audio::{Cue, CueConfig, CueEngine};
fn render(cue: Cue, config: CueConfig, chunk: usize) -> Vec<i16> {
    let mut engine = CueEngine::new(cue, config).unwrap();
    let mut pcm = Vec::new();
    let mut block = vec![123; chunk];
    loop {
        let n = engine.fill(&mut block);
        assert!(block[n..].iter().all(|&s| s == 0));
        if n == 0 {
            break;
        }
        pcm.extend_from_slice(&block[..n]);
    }
    assert_eq!(pcm.len(), engine.total_samples());
    pcm
}
#[test]
fn touch_transients_are_chunk_invariant_bounded_and_decay() {
    for cue in Cue::ALL {
        for rate in [44_100, 48_000] {
            let config = CueConfig {
                sample_rate: rate,
                ..CueConfig::default()
            };
            let pcm = render(cue, config, 512);
            assert_eq!(pcm, render(cue, config, 127));
            assert_eq!(pcm[0], 0);
            assert_eq!(*pcm.last().unwrap(), 0);
            assert!(pcm.iter().all(|v| v.unsigned_abs() <= 27853));
            let energy = |a: &[i16]| a.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
            if matches!(cue, Cue::TouchDown | Cue::TouchClick) {
                let split =
                    (rate as f64 * if cue == Cue::TouchDown { 0.055 } else { 0.010 }) as usize;
                assert!(energy(&pcm[..split]) > 4. * energy(&pcm[split..]));
                let window = (rate as usize / 2000).max(1);
                let peak = pcm
                    .windows(window)
                    .enumerate()
                    .max_by(|a, b| energy(a.1).total_cmp(&energy(b.1)))
                    .unwrap()
                    .0;
                let ms = (peak + window / 2) as f64 * 1000. / rate as f64;
                let expected = if cue == Cue::TouchDown {
                    27.0..34.0
                } else {
                    3.0..5.0
                };
                assert!(expected.contains(&ms), "{cue:?} impact peaked at {ms} ms");
            } else {
                assert!(
                    pcm.iter().any(|&v| v.unsigned_abs() > 800),
                    "{cue:?} silent"
                );
            }
            let duration = match cue {
                Cue::TouchDown => 0.250,
                Cue::TouchClick => 0.058,
                Cue::LoadingTick => 0.014,
                Cue::Confirm => 0.145,
                Cue::ResetWarn => 0.190,
            };
            assert_eq!(pcm.len(), (duration * rate as f64 + 0.5) as usize);
        }
    }
}
#[test]
fn touch_controls_and_invalid_values() {
    for cue in Cue::ALL {
        let base = render(cue, CueConfig::default(), 512);
        assert_ne!(
            base,
            render(
                cue,
                CueConfig {
                    pitch: 1.5,
                    ..CueConfig::default()
                },
                512
            )
        );
        assert!(
            render(
                cue,
                CueConfig {
                    gain: 0.,
                    ..CueConfig::default()
                },
                512
            )
            .iter()
            .all(|&s| s == 0)
        );
        for v in [f32::NAN, f32::INFINITY, -1., 3.] {
            assert!(
                CueEngine::new(
                    cue,
                    CueConfig {
                        pitch: v,
                        ..CueConfig::default()
                    }
                )
                .is_err()
            );
            assert!(
                CueEngine::new(
                    cue,
                    CueConfig {
                        gain: v,
                        ..CueConfig::default()
                    }
                )
                .is_err()
            );
        }
    }
    assert!(
        CueEngine::new(
            Cue::TouchDown,
            CueConfig {
                sample_rate: 0,
                ..CueConfig::default()
            }
        )
        .is_err()
    );
}
