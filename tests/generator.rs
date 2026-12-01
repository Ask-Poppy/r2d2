use r2d2_audio::{Act, Config, Contour, Engine, Intent, Mood};

fn render(intent: Intent, seed: u32) -> Vec<i16> {
    let mut engine = Engine::empty();
    engine
        .reset_intent(
            intent,
            Config {
                seed,
                ..Config::default()
            },
        )
        .unwrap();
    let mut pcm = vec![0; engine.total_samples()];
    engine.fill(&mut pcm);
    pcm
}

const CALM: Intent = Intent {
    duration_ms: 1500.,
    ..Intent::new(Act::Oops, 0.2)
};
const BRIGHT: Intent = Intent {
    duration_ms: 900.,
    ..Intent::new(Act::Curious, 0.8)
};

#[test]
fn every_seed_is_a_fresh_bounded_take_of_the_requested_length() {
    for intent in [CALM, BRIGHT] {
        let mut previous = Vec::new();
        for seed in 0..100 {
            let pcm = render(intent, seed);
            let ms = pcm.len() as f32 * 1000. / 44_100.;
            assert!(
                (ms - intent.duration_ms).abs() < 60.,
                "{ms} ms for {intent:?}"
            );
            assert!(pcm.iter().any(|&v| v.unsigned_abs() > 2000));
            assert_eq!((pcm[0], pcm[pcm.len() - 1]), (0, 0));
            assert_ne!(pcm, previous, "seed {seed} repeated the previous take");
            previous = pcm;
        }
    }
}

#[test]
fn energy_raises_the_register() {
    let median = |intent: Intent, seed| {
        let contour = Contour::for_intent(intent, seed).unwrap();
        let mut pitches: Vec<f32> = contour.knots().iter().map(|k| k.hz).collect();
        pitches.sort_by(f32::total_cmp);
        pitches[pitches.len() / 2]
    };
    for seed in 0..40 {
        let calm = median(Intent::new(Act::Acknowledge, 0.1), seed);
        let bright = median(Intent::new(Act::Acknowledge, 0.9), seed);
        assert!(
            bright > calm * 1.2,
            "seed {seed}: bright {bright} vs calm {calm}"
        );
    }
}

#[test]
fn invalid_intent_is_rejected() {
    let mut engine = Engine::empty();
    for bad in [
        Intent {
            energy: 1.5,
            ..CALM
        },
        Intent {
            duration_ms: 100.,
            ..CALM
        },
        Intent {
            energy: f32::NAN,
            ..CALM
        },
    ] {
        assert!(engine.reset_intent(bad, Config::default()).is_err());
    }
}

#[test]
fn oops_and_goodbye_always_fall_overall() {
    for act in [Act::Oops, Act::Goodbye] {
        for seed in 0..100 {
            let c = Contour::for_intent(Intent::new(act, 0.3), seed).unwrap();
            let ks = c.knots();
            assert!(
                ks.last().unwrap().hz < ks[0].hz,
                "{act:?} seed {seed} did not fall"
            );
        }
    }
}

#[test]
fn every_act_and_mood_produces_fresh_audible_takes() {
    for &(name, act) in Act::ALL.iter() {
        let intent = Intent::new(act, 0.5);
        let mut prev = Vec::new();
        for seed in 1..20 {
            let pcm = render(intent, seed);
            assert!(
                pcm.iter().any(|&v| v.unsigned_abs() > 1500),
                "{name} silent"
            );
            assert_ne!(pcm, prev, "{name} seed {seed} repeated");
            prev = pcm;
        }
    }
    for mood in Mood::ALL {
        let pcm = render(Intent::for_mood(mood), 1);
        assert!(
            pcm.iter().any(|&v| v.unsigned_abs() > 1500),
            "{mood:?} silent"
        );
    }
}
