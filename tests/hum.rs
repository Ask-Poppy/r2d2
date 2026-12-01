use r2d2_audio::{Config, Contour, Engine, Error, Key, MAX_KNOTS};
use std::{f32::consts::TAU, fs, process::Command};

const fn key(ms: f32, hz: f32, pressure: f32) -> Key {
    Key { ms, hz, pressure }
}

#[test]
fn keys_render_with_pauses_and_reject_invalid_contours() {
    let keys = [
        key(0., 300., 0.),
        key(100., 400., 1.),
        key(200., 380., 0.),
        key(500., 380., 0.),
        key(560., 300., 0.8),
        key(700., 250., 0.),
    ];
    let contour = Contour::from_keys(&keys).unwrap();
    assert_eq!(contour.knots().len(), 6);
    assert!((contour.duration_ms() - 700.).abs() < 1e-3);
    let mut engine = Engine::new(contour, Config::default()).unwrap();
    let mut pcm = vec![0; engine.total_samples()];
    assert_eq!(engine.fill(&mut pcm), pcm.len());
    assert!(pcm.iter().any(|&v| v.unsigned_abs() > 3000));
    assert_eq!((pcm[0], pcm[pcm.len() - 1]), (0, 0));

    let backwards = [key(100., 300., 0.), key(50., 300., 1.)];
    assert_eq!(
        Contour::from_keys(&backwards).err(),
        Some(Error::InvalidParameter)
    );
    let too_high = [key(0., 300., 0.), key(50., 5000., 1.)];
    assert_eq!(
        Contour::from_keys(&too_high).err(),
        Some(Error::InvalidParameter)
    );
    let many: Vec<Key> = (0..MAX_KNOTS + 2)
        .map(|i| key(i as f32 * 20., 300., 0.5))
        .collect();
    assert_eq!(Contour::from_keys(&many).err(), Some(Error::PhraseFull));
}

#[test]
fn a_rising_hum_becomes_a_rising_poppy_contour() {
    let dir = std::env::temp_dir().join(format!("r2d2-hum-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (input, output, keys) = (
        dir.join("in.wav"),
        dir.join("out.wav"),
        dir.join("keys.json"),
    );
    // 0.2 s silence, a 0.6 s 130→200 Hz glide with harmonics, 0.2 s silence.
    let rate = 44_100;
    let mut phase = 0f32;
    let pcm: Vec<i16> = (0..rate)
        .map(|i| {
            let t = (i as f32 / rate as f32 - 0.2) / 0.6;
            if !(0. ..1.).contains(&t) {
                return 0;
            }
            phase += 130. * (200f32 / 130.).powf(t) / rate as f32;
            let v = (1..=3)
                .map(|k| (TAU * k as f32 * phase).sin() / k as f32)
                .sum::<f32>();
            (v * 0.4 * (std::f32::consts::PI * t).sin() * 32767.) as i16
        })
        .collect();
    let mut wav = Vec::new();
    for chunk in [
        &b"RIFF"[..],
        &(36 + 2 * pcm.len() as u32).to_le_bytes(),
        b"WAVEfmt ",
    ] {
        wav.extend_from_slice(chunk);
    }
    for v in [16u32, 1 | 1 << 16, rate, 2 * rate, 2 | 16 << 16] {
        wav.extend_from_slice(&v.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(2 * pcm.len() as u32).to_le_bytes());
    pcm.iter()
        .for_each(|v| wav.extend_from_slice(&v.to_le_bytes()));
    fs::write(&input, wav).unwrap();

    let status = Command::new(env!("CARGO_BIN_EXE_r2d2"))
        .args([
            "hum",
            input.to_str().unwrap(),
            output.to_str().unwrap(),
            "--keys",
            keys.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = fs::read_to_string(&keys).unwrap();
    let hz: Vec<f32> = json
        .split("\"hz\": ")
        .skip(1)
        .map(|s| s.split(',').next().unwrap().parse().unwrap())
        .collect();
    assert!(hz.len() >= 3, "{json}");
    assert!(
        hz.last().unwrap() / hz[0] > 1.5,
        "rise must survive and widen: {json}"
    );
    assert!(fs::metadata(&output).unwrap().len() > 44);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn syllables_one_frame_apart_still_make_a_phrase() {
    let dir = std::env::temp_dir().join(format!("r2d2-hum-gap-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (input, output) = (dir.join("in.wav"), dir.join("out.wav"));
    // Two 0.3 s hums separated by only 12 ms of silence.
    let rate = 44_100u32;
    let mut phase = 0f32;
    let pcm: Vec<i16> = (0..rate)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let on = (0.1..0.4).contains(&t) || (0.412..0.712).contains(&t);
            if !on {
                return 0;
            }
            phase += 160. / rate as f32;
            ((TAU * phase).sin() * 0.4 * 32767.) as i16
        })
        .collect();
    let mut wav = Vec::new();
    for chunk in [
        &b"RIFF"[..],
        &(36 + 2 * pcm.len() as u32).to_le_bytes(),
        b"WAVEfmt ",
    ] {
        wav.extend_from_slice(chunk);
    }
    for v in [16u32, 1 | 1 << 16, rate, 2 * rate, 2 | 16 << 16] {
        wav.extend_from_slice(&v.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(2 * pcm.len() as u32).to_le_bytes());
    pcm.iter()
        .for_each(|v| wav.extend_from_slice(&v.to_le_bytes()));
    fs::write(&input, wav).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_r2d2"))
        .args(["hum", input.to_str().unwrap(), output.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(
        status.success(),
        "a quick two-syllable hum must not be rejected"
    );
    fs::remove_dir_all(dir).unwrap();
}
