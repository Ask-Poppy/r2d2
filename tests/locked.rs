//! The approved device sounds. Hashes were taken from the firmware's vendored
//! copy (device HEAD 75a6879c) and proved byte-identical to this source on
//! 2026-11-12. Seed 1 of each favourite is the approved take. Other seeds were
//! re-pinned the same day when Simon asked the favourites to vary more per seed.
//! Change them only when Simon approves a new sound.
use r2d2_audio::{Config, Cue, CueConfig, CueEngine, Engine, Mood};

fn fnv(pcm: &[i16]) -> u64 {
    pcm.iter().fold(0xcbf2_9ce4_8422_2325, |h, &v| {
        (h ^ v as u16 as u64).wrapping_mul(0x100_0000_01b3)
    })
}

fn mood(mood: Mood, seed: u32) -> u64 {
    let mut engine = Engine::empty();
    engine
        .reset_mood(
            mood,
            Config {
                sample_rate: 48_000,
                seed,
                ..Config::default()
            },
        )
        .unwrap();
    let mut pcm = vec![0; engine.total_samples()];
    engine.fill(&mut pcm);
    fnv(&pcm)
}

fn cue(cue: Cue, pitch: f32, speed: f32, gain: f32) -> u64 {
    let config = CueConfig {
        sample_rate: 48_000,
        pitch,
        speed,
        gain,
        seed: 42,
    };
    let mut engine = CueEngine::new(cue, config).unwrap();
    let mut pcm = vec![0; engine.total_samples()];
    engine.fill(&mut pcm);
    fnv(&pcm)
}

pub fn snapshot() -> Vec<(String, u64)> {
    let mut out = Vec::new();
    for m in [
        Mood::Yawn,
        Mood::Awake,
        Mood::Shaken,
        Mood::Sad,
        Mood::Bored,
        Mood::Waiting,
    ] {
        for seed in [0, 1, 42, 1901, u32::MAX] {
            out.push((format!("{m:?}/{seed}"), mood(m, seed)));
        }
    }
    // The firmware's touch settings in procedural.rs.
    out.push(("TouchClick".into(), cue(Cue::TouchClick, 1.25, 1.5, 1.0)));
    out.push(("TouchDown".into(), cue(Cue::TouchDown, 1.0, 2.0, 0.5)));
    out
}

const LOCKED: &str = include_str!("locked.txt");

#[test]
fn approved_device_sounds_are_unchanged() {
    let actual: String = snapshot()
        .iter()
        .map(|(k, h)| format!("{k} {h:016x}\n"))
        .collect();
    if LOCKED.is_empty() {
        panic!("locked.txt is empty; paste:\n{actual}");
    }
    assert_eq!(actual, LOCKED, "an approved sound changed");
}
