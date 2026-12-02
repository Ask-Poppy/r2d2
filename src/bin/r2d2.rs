use r2d2_audio::{
    Act, CUES, Config, Contour, Creature, Cue, CueConfig, CueEngine, CueKnot, CuePatch, Engine,
    Event, HapticKind, Intent, Key, MAX_CUE_KNOTS, MAX_KNOTS, Macro, Modifier, Mood, PatchEngine,
    Personality, SyncKind, TutorCue, VisualKind, lookup_cue_patch, validate_cue_bank,
};
use std::{
    env,
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const PREVIEW_GAIN: f32 = 0.35;

fn render_cue(cue: Cue, config: Config) -> Result<Vec<i16>> {
    // Match shipping firmware `runtime/src/dsp.rs` defaults for each tactile cue.
    let (base_pitch, speed, base_gain) = match cue {
        Cue::TouchClick => (1.25, 1.5, 1.0),
        Cue::TouchDown => (1.0, 2.0, 0.5),
        Cue::LoadingTick => {
            let p = match config.seed % 3 {
                0 => 1.00,
                1 => 1.05,
                _ => 1.10,
            };
            (p, 1.0, 1.0)
        }
        Cue::Confirm | Cue::ResetWarn => (1.0, 1.0, 1.0),
    };
    let mut engine = CueEngine::new(
        cue,
        CueConfig {
            sample_rate: config.sample_rate,
            pitch: (base_pitch * config.pitch).clamp(0.5, 2.0),
            speed,
            gain: (base_gain * config.gain).clamp(0.0, 1.0),
            seed: config.seed,
        },
    )
    .map_err(|e| format!("invalid touch settings: {e:?}"))?;
    let mut pcm = vec![0; engine.total_samples()];
    engine.fill(&mut pcm);
    for sample in &mut pcm {
        *sample = (*sample as f32 * PREVIEW_GAIN) as i16;
    }
    Ok(pcm)
}

fn render(mood: Mood, config: Config) -> Result<Vec<i16>> {
    let engine = Engine::new(Contour::for_mood(mood, config.seed), config)
        .map_err(|e| format!("invalid synthesis settings: {e:?}"))?;
    Ok(collect(engine))
}

fn collect(mut engine: Engine) -> Vec<i16> {
    let mut samples = Vec::with_capacity(engine.total_samples());
    let mut block = [0; 512];
    loop {
        let count = engine.fill(&mut block);
        if count == 0 {
            break;
        }
        samples.extend(
            block[..count]
                .iter()
                .map(|&v| (v as f32 * PREVIEW_GAIN) as i16),
        );
    }
    samples
}

fn wav(path: &Path, samples: &[i16], rate: u32) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let size = u32::try_from(samples.len() * 2)?;
    let mut out = BufWriter::new(File::create(path)?);
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + size).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?;
    out.write_all(&(rate * 2).to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&16u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&size.to_le_bytes())?;
    for sample in samples {
        out.write_all(&sample.to_le_bytes())?;
    }
    out.flush()?;
    Ok(())
}

fn stats(name: &str, samples: &[i16], rate: u32) {
    let peak = samples
        .iter()
        .map(|s| (*s as f32).abs() / 32768.0)
        .fold(0.0f32, f32::max);
    let rms = (samples
        .iter()
        .map(|&s| (s as f64 / 32768.0).powi(2))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt();
    println!(
        "{name:12} {:5.3}s  peak {peak:.3}  RMS {:5.1} dBFS",
        samples.len() as f32 / rate as f32,
        20.0 * rms.log10()
    );
}

fn gallery(out: &Path, config: Config) -> Result<()> {
    fs::create_dir_all(out)?;
    let mut html = String::from(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Droid voice · listening bench</title>
<style>body{font:16px system-ui;background:#101a1c;color:#e2eeea;max-width:1060px;margin:48px auto;padding:0 24px}h1{font-size:40px;letter-spacing:-1.5px}p{color:#adc2bd;line-height:1.6}table{width:100%;border-collapse:collapse}th,td{text-align:left;padding:18px 8px;border-bottom:1px solid #304441}th{color:#a9daca}audio{max-width:100%;width:300px}a{color:#92dcca}code{color:#cbe6a5}.scroll{overflow-x:auto}small{color:#adc2bd}</style>
<h1>Droid voice / listening bench</h1><p>Procedural Rust synthesis. Continuous pitch, evolving harmonics, staggered breath and seeded performance.<br>Both columns use the firmware’s 35% SFX scalar. No loudness normalization; laptop playback is not a speaker test.</p>
<p>Play one sound at a time. The original files are references; the synthesized sounds are new performances.</p><div class="scroll"><table><thead><tr><th>Expression</th><th>Procedural</th><th>Firmware reference</th></tr></thead><tbody>"#,
    );
    let mut reel = Vec::new();
    for mood in Mood::ALL {
        let samples = render(mood, config)?;
        stats(mood.name(), &samples, config.sample_rate);
        wav(
            &out.join(format!("{}.wav", mood.name())),
            &samples,
            config.sample_rate,
        )?;
        if !reel.is_empty() {
            reel.resize(reel.len() + config.sample_rate as usize / 2, 0);
        }
        reel.extend_from_slice(&samples);
        let reference = match mood {
            Mood::Awake => Some("startup_awake"),
            Mood::Yawn => Some("startup_yawn"),
            Mood::Shaken => Some("startup_shaken"),
            Mood::Ready => Some("ready"),
            _ => None,
        };
        let reference_player = reference.filter(|name| out.join(format!("references/{name}.wav")).exists())
            .map(|name| format!(r#"<audio controls preload="none" aria-label="Reference {name}" src="references/{name}.wav"></audio>"#))
            .unwrap_or_else(|| "<small>—</small>".to_owned());
        html.push_str(&format!(r#"<tr><th scope="row">{0}</th><td><audio controls preload="none" aria-label="Generated {0}" src="{0}.wav"></audio></td><td>{reference_player}</td></tr>"#, mood.name()));
    }
    wav(&out.join("demo.wav"), &reel, config.sample_rate)?;
    html.push_str(&format!(
        "</tbody></table></div><p>Seed {} · pitch {}× · speed {}× · character {} · warble {}× · {} Hz mono</p>",
        config.seed, config.pitch, config.speed, config.character, config.warble, config.sample_rate
    ));
    html.push_str(r#"<p><a href="demo.wav">All expressions as one WAV</a>"#);
    if out.join("references/analysis.json").exists() {
        html.push_str(r#" · <a href="references/analysis.json">Reference measurements</a>"#);
    }
    html.push_str("</p><h2>Touch feedback · separate transient synthesizer</h2><p>Short damped chirps and clicks, generated without the voice model.</p>");
    for cue in Cue::ALL {
        let samples = render_cue(
            cue,
            Config {
                pitch: 1.0,
                ..config
            },
        )?;
        wav(
            &out.join(format!("{}.wav", cue.name())),
            &samples,
            config.sample_rate,
        )?;
        html.push_str(&format!(r#"<p>{0}<br><audio controls preload="none" src="{0}.wav" aria-label="Generated {0}"></audio></p>"#, cue.name()));
    }
    html.push_str(r#"</p><script>document.addEventListener('play', e => {for(const a of document.querySelectorAll('audio'))if(a!==e.target)a.pause()},true)</script></html>"#);
    fs::write(out.join("index.html"), html)?;
    println!("Listening bench: {}", out.join("index.html").display());
    Ok(())
}

fn bench(config: Config) -> Result<()> {
    let mut times = Vec::new();
    let mut checksum = 0i64;
    let start = Instant::now();
    let mut total = 0usize;
    for seed in 1..=100 {
        for mood in Mood::ALL {
            let mut engine = Engine::new(Contour::for_mood(mood, seed), Config { seed, ..config })
                .map_err(|e| format!("{e:?}"))?;
            let mut block = [0i16; 512];
            while !engine.is_finished() {
                let t = Instant::now();
                let n = engine.fill(std::hint::black_box(&mut block));
                times.push(t.elapsed().as_nanos());
                total += n;
                checksum += std::hint::black_box(block[0]) as i64;
            }
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    times.sort_unstable();
    println!(
        "Host only: {:.1} audio seconds in {:.3}s ({:.1}× realtime)",
        total as f64 / config.sample_rate as f64,
        elapsed,
        total as f64 / config.sample_rate as f64 / elapsed
    );
    println!(
        "512-sample block: p99 {:.1} µs; worst {:.1} µs; deadline {:.1} µs",
        times[times.len() * 99 / 100] as f64 / 1000.,
        times[times.len() - 1] as f64 / 1000.,
        512e6 / config.sample_rate as f64
    );
    println!(
        "Engine {} bytes; Contour {} bytes; PatchEngine {} bytes; CuePatch {} bytes; Creature {} bytes; caller buffer 1024 bytes; sine table 1028 bytes in read-only storage; checksum {checksum}",
        std::mem::size_of::<Engine>(),
        std::mem::size_of::<Contour>(),
        std::mem::size_of::<PatchEngine>(),
        std::mem::size_of::<CuePatch>(),
        std::mem::size_of::<Creature>()
    );
    let patch_start = Instant::now();
    let mut patch_total = 0usize;
    let mut patch_sum = 0i64;
    for seed in 1..=200 {
        for tc in TutorCue::ALL {
            let mut pe = PatchEngine::new(
                tc.patch(),
                None,
                tc.default_modifier(),
                config.sample_rate,
                seed,
            )
            .map_err(|e| format!("{e:?}"))?;
            let mut block = [0i16; 512];
            while !pe.is_finished() {
                let n = pe.fill(std::hint::black_box(&mut block));
                patch_total += n;
                patch_sum += std::hint::black_box(block[1]) as i64;
            }
        }
    }
    let patch_el = patch_start.elapsed().as_secs_f64();
    println!(
        "Tutor cues (2000 renders): {:.1} audio seconds in {:.3}s ({:.1}× realtime); checksum {patch_sum}",
        patch_total as f64 / config.sample_rate as f64,
        patch_el,
        patch_total as f64 / config.sample_rate as f64 / patch_el
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "r2d2 demo [output-dir] [--seed N --pitch 0.5..2 --speed 0.5..2 --character 0..1 --warble 0..2 --gain 0..1 --rate 44100|48000]\nr2d2 render <mood> <output.wav> [same options]\nr2d2 cue <touch-down|touch-click|loading-tick|confirm|reset-warn> <output.wav> [--pitch N --gain N --seed N --rate N]\nr2d2 patch <tutor-cue-or-spec> <output.wav> [--material 0..1 --bounce 0..1 --semitones -12..12 --focus --anticipate --cues poppy.cues --sync sync.json --seed N --rate N]\nr2d2 capture <input.wav> <output.wav> [--spec spec.json --register 0.75..1.25 --range 0.5..3 --seed N --rate N]\nr2d2 scene <output.wav> \"0 wake, 2200 step-done, 4000 solved, 14000 sleep\" [--sounds poppy.character --sync sync.json --seed N --register N --warmth N --liveliness N]\n  events: wake touched touch-click touch-down shaken head-shake listening thinking reply error success alert idle sleep charging + tutor cues + focus-on focus-off\nr2d2 hum <input.wav> <output.wav> [--keys keys.json --register 0.75..1.25 --range 0.5..3]\nr2d2 gen <output.wav> [--as <mood> | --act <act> --energy 0..1 --duration 200..3500] [--seed N]\n  acts: hello acknowledge listening working curious got-it oops alert goodbye head-shake charge\nr2d2 bench [voice options]\nr2d2 list\nr2d2 list-cues\nr2d2 list-tutor-cues\nMoods: {}\nWAVs include the firmware 35% SFX scalar.",
            Mood::ALL.map(Mood::name).join(", ")
        );
        return Ok(());
    }
    let mut config = Config::default();
    let mut personality = Personality::default();
    let mut keys_out = None;
    let mut spec_out = None;
    let mut sync_out = None;
    let mut character = None;
    let mut cues_bank = None;
    let mut opt_material: Option<f32> = None;
    let mut opt_bounce: Option<f32> = None;
    let mut modifier = Modifier::NONE;
    let mut modifier_set_anticipate = false;
    let mut range = 1.6;
    let mut intent = Intent::new(Act::Acknowledge, 0.5);
    let mut positional = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if args[i].starts_with("--") {
            if matches!(args[i].as_str(), "--focus" | "--anticipate") {
                if !matches!(args[0].as_str(), "patch" | "scene") {
                    return Err("option only applies to patch or scene".into());
                }
                if args[i] == "--focus" {
                    modifier.focus = true;
                } else {
                    modifier.anticipate = true;
                    modifier_set_anticipate = true;
                }
                i += 1;
                continue;
            }
            if args[0] == "cue"
                && matches!(args[i].as_str(), "--speed" | "--character" | "--warble")
            {
                return Err(
                    "touch cues use pitch, gain and seed; voice controls do not apply".into(),
                );
            }
            let allowed = match args[0].as_str() {
                "scene" => matches!(
                    args[i].as_str(),
                    "--seed"
                        | "--register"
                        | "--warmth"
                        | "--liveliness"
                        | "--rate"
                        | "--sounds"
                        | "--cues"
                        | "--sync"
                ),
                "patch" => matches!(
                    args[i].as_str(),
                    "--material"
                        | "--bounce"
                        | "--semitones"
                        | "--cues"
                        | "--sync"
                        | "--seed"
                        | "--rate"
                        | "--gain"
                ),
                "hum" => matches!(
                    args[i].as_str(),
                    "--keys" | "--register" | "--range" | "--seed" | "--rate"
                ),
                "capture" => matches!(
                    args[i].as_str(),
                    "--spec" | "--register" | "--range" | "--seed" | "--rate"
                ),
                "gen" => matches!(
                    args[i].as_str(),
                    "--act" | "--energy" | "--duration" | "--seed" | "--as" | "--rate"
                ),
                _ => !matches!(
                    args[i].as_str(),
                    "--energy"
                        | "--duration"
                        | "--register"
                        | "--warmth"
                        | "--liveliness"
                        | "--material"
                        | "--bounce"
                        | "--semitones"
                        | "--cues"
                        | "--sync"
                ),
            };
            if !allowed {
                return Err("option does not apply to this command; see --help".into());
            }
            let value = args.get(i + 1).ok_or("missing option value")?;
            match args[i].as_str() {
                "--energy" => intent.energy = value.parse()?,
                "--act" => {
                    intent.act = Act::parse(value).ok_or(
                        "unknown act; use hello, acknowledge, listening, working, curious, got-it, oops, alert, goodbye, head-shake or charge",
                    )?
                }
                "--as" => {
                    intent = Intent::for_mood(Mood::parse(value).ok_or("unknown sound for --as")?)
                }
                "--duration" => intent.duration_ms = value.parse()?,
                "--register" => personality.register = value.parse()?,
                "--warmth" => personality.warmth = value.parse()?,
                "--liveliness" => personality.liveliness = value.parse()?,
                "--seed" => config.seed = value.parse()?,
                "--pitch" => config.pitch = value.parse()?,
                "--speed" => config.speed = value.parse()?,
                "--character" => config.character = value.parse()?,
                "--warble" => config.warble = value.parse()?,
                "--gain" => config.gain = value.parse()?,
                "--rate" => config.sample_rate = value.parse()?,
                "--keys" => keys_out = Some(PathBuf::from(value)),
                "--spec" => spec_out = Some(PathBuf::from(value)),
                "--sync" => sync_out = Some(PathBuf::from(value)),
                "--sounds" => character = Some(fs::read_to_string(value)?),
                "--cues" => {
                    let bank = fs::read_to_string(value)?;
                    validate_cue_bank(&bank)
                        .map_err(|e| format!("invalid .cues bank: {e:?}"))?;
                    cues_bank = Some(bank);
                }
                "--material" => opt_material = Some(value.parse()?),
                "--bounce" => opt_bounce = Some(value.parse()?),
                "--semitones" => modifier.semitones = value.parse()?,
                "--range" => range = value.parse()?,
                other => return Err(format!("unknown option: {other}").into()),
            }
            i += 2;
        } else {
            positional.push(args[i].as_str());
            i += 1;
        }
    }
    match args[0].as_str() {
        "list-cues" if positional.is_empty() => {
            for cue in Cue::ALL {
                println!("{}", cue.name());
            }
            Ok(())
        }
        "list-tutor-cues" if positional.is_empty() => {
            for cue in TutorCue::ALL {
                println!("{}", cue.name());
            }
            Ok(())
        }
        "cue" if positional.len() == 2 => {
            let cue = Cue::parse(positional[0]).ok_or("unknown touch cue")?;
            let samples = render_cue(cue, config)?;
            wav(Path::new(positional[1]), &samples, config.sample_rate)?;
            stats(cue.name(), &samples, config.sample_rate);
            Ok(())
        }
        "patch" if positional.len() == 2 => {
            let bank = cues_bank.as_deref().unwrap_or(CUES);
            let mut patch = if let Some(p) = lookup_cue_patch(bank, positional[0]) {
                if !modifier_set_anticipate && let Some(tc) = TutorCue::parse(positional[0]) {
                    modifier.anticipate = tc.default_modifier().anticipate;
                }
                p
            } else {
                CuePatch::parse_spec(positional[0])
                    .map_err(|_| "unknown tutor cue name or invalid patch spec")?
            };
            let macros = Macro {
                material: opt_material.unwrap_or(patch.macros.material),
                bounce: opt_bounce.unwrap_or(patch.macros.bounce),
            };
            if config.gain != 1.0 {
                patch.gain = (patch.gain * config.gain).clamp(0.0, 1.0);
            }
            let mut pe = PatchEngine::new(
                patch,
                Some(macros),
                modifier,
                config.sample_rate,
                config.seed,
            )
            .map_err(|e| format!("invalid patch settings: {e:?}"))?;
            let impact_ms = pe.impact_sample() as f32 * 1000.0 / config.sample_rate as f32;
            let mut samples = vec![0i16; pe.total_samples()];
            pe.fill(&mut samples);
            for s in &mut samples {
                *s = (*s as f32 * PREVIEW_GAIN) as i16;
            }
            wav(Path::new(positional[1]), &samples, config.sample_rate)?;
            stats("patch", &samples, config.sample_rate);
            if let Some(sync_path) = sync_out {
                let visual = if let Some(tc) = TutorCue::parse(positional[0]) {
                    match tc {
                        TutorCue::TryAgain => "gentle-wiggle",
                        TutorCue::HintNudge => "listen-perk",
                        TutorCue::StepDone => "nod",
                        TutorCue::IdeaChime | TutorCue::Solved => "warm-smile",
                        TutorCue::FocusBell => "wake-glow",
                    }
                } else {
                    "nod"
                };
                let json = format!(
                    "[{{\"ms\": {:.1}, \"kind\": \"haptic\", \"detail\": \"impact\"}}, {{\"ms\": {:.1}, \"kind\": \"visual\", \"detail\": \"{}\"}}]\n",
                    impact_ms, impact_ms, visual
                );
                fs::write(sync_path, json)?;
            }
            Ok(())
        }
        "list" if positional.is_empty() => {
            for mood in Mood::ALL {
                println!("{}", mood.name());
            }
            Ok(())
        }
        "demo" if positional.len() <= 1 => gallery(
            &PathBuf::from(positional.first().copied().unwrap_or("output")),
            config,
        ),
        "render" if positional.len() == 2 => {
            let mood = Mood::parse(positional[0]).ok_or("unknown mood; use --help")?;
            let samples = render(mood, config)?;
            wav(Path::new(positional[1]), &samples, config.sample_rate)?;
            stats(mood.name(), &samples, config.sample_rate);
            Ok(())
        }
        "scene" if positional.len() == 2 => {
            let text: &'static str = Box::leak(character.unwrap_or_default().into_boxed_str());
            let bank = cues_bank.as_deref().unwrap_or(CUES);
            let mut creature =
                Creature::with_character(config.seed, personality, config.sample_rate, text)
                    .map_err(|e| format!("invalid personality or character file: {e:?}"))?;
            if modifier.focus {
                creature.set_focus(true);
            }
            let rate = config.sample_rate as u64;
            let mut samples = Vec::new();
            let mut sync_log = Vec::new();
            let drain_sync =
                |creature: &mut Creature, base_samples: usize, log: &mut Vec<String>| {
                    while let Some(ev) = creature.poll_sync() {
                        let at_samples = base_samples + ev.sample_offset as usize;
                        let ms = at_samples as f64 * 1000.0 / rate as f64;
                        let (kind, detail) = match ev.kind {
                            SyncKind::Haptic(h) => (
                                "haptic",
                                match h {
                                    HapticKind::Press => "press",
                                    HapticKind::Release => "release",
                                    HapticKind::Tick => "tick",
                                    HapticKind::ConfirmTap => "confirm-tap",
                                    HapticKind::WarmChime => "warm-chime",
                                    HapticKind::GentleNudge => "gentle-nudge",
                                    HapticKind::ResetPulse => "reset-pulse",
                                },
                            ),
                            SyncKind::Visual(v) => (
                                "visual",
                                match v {
                                    VisualKind::WakeGlow => "wake-glow",
                                    VisualKind::Blink => "blink",
                                    VisualKind::ListenPerk => "listen-perk",
                                    VisualKind::ThinkPulse => "think-pulse",
                                    VisualKind::Nod => "nod",
                                    VisualKind::WarmSmile => "warm-smile",
                                    VisualKind::GentleWiggle => "gentle-wiggle",
                                    VisualKind::AlertFlash => "alert-flash",
                                    VisualKind::SleepFade => "sleep-fade",
                                },
                            ),
                        };
                        log.push(format!(
                            "  {{\"ms\": {:.1}, \"kind\": \"{}\", \"detail\": \"{}\"}}",
                            ms, kind, detail
                        ));
                    }
                };
            let fill = |creature: &mut Creature, samples: &mut Vec<i16>, count: usize| {
                let mut block = vec![0; count];
                let n = creature.fill(&mut block);
                samples.extend(block[..n].iter().map(|&v| (v as f32 * PREVIEW_GAIN) as i16));
                samples.resize(samples.len() + count - n, 0);
            };
            for (at, action) in scene(positional[1], bank)? {
                let due = (at as u64 * rate / 1000) as usize;
                if due > samples.len() {
                    let gap = due - samples.len();
                    fill(&mut creature, &mut samples, gap);
                }
                match action {
                    SceneAction::Event(ev) => creature.event(ev, at),
                    SceneAction::Tutor(tc) => creature.tutor_cue(tc, at),
                    SceneAction::Patch(p) => {
                        let _ = creature.play_patch(p, Modifier::NONE);
                    }
                    SceneAction::Focus(on) => creature.set_focus(on),
                }
                drain_sync(&mut creature, samples.len(), &mut sync_log);
            }
            for _ in 0..rate as usize * 4 / 512 {
                if creature.is_finished() {
                    break;
                }
                fill(&mut creature, &mut samples, 512);
                drain_sync(&mut creature, samples.len(), &mut sync_log);
            }
            wav(Path::new(positional[0]), &samples, config.sample_rate)?;
            stats("scene", &samples, config.sample_rate);
            if let Some(sync_path) = sync_out {
                fs::write(sync_path, format!("[\n{}\n]\n", sync_log.join(",\n")))?;
            }
            Ok(())
        }
        "gen" if positional.len() == 1 => {
            let mut engine = Engine::empty();
            engine
                .reset_intent(intent, config)
                .map_err(|e| format!("invalid intent: {e:?}"))?;
            let samples = collect(engine);
            wav(Path::new(positional[0]), &samples, config.sample_rate)?;
            stats("gen", &samples, config.sample_rate);
            Ok(())
        }
        "hum" if positional.len() == 2 => {
            if !(0.5..=3.).contains(&range) || !(0.75..=1.25).contains(&personality.register) {
                return Err("--range must be 0.5..3 and --register 0.75..1.25".into());
            }
            let (input, rate) = read_wav(Path::new(positional[0]))?;
            let keys = hum(&input, rate, 330. * personality.register, range)?;
            let mut engine = Engine::empty();
            engine
                .reset_keys(keys.iter().copied(), config)
                .map_err(|e| format!("hum did not fit a contour: {e:?}"))?;
            let samples = collect(engine);
            wav(Path::new(positional[1]), &samples, config.sample_rate)?;
            stats("hum", &samples, config.sample_rate);
            if let Some(path) = keys_out {
                let rows: Vec<String> = keys
                    .iter()
                    .map(|k| {
                        format!(
                            "  {{\"ms\": {:.1}, \"hz\": {:.1}, \"pressure\": {:.3}}}",
                            k.ms, k.hz, k.pressure
                        )
                    })
                    .collect();
                fs::write(path, format!("[\n{}\n]\n", rows.join(",\n")))?;
            }
            Ok(())
        }
        "capture" if positional.len() == 2 => {
            if !(0.5..=3.).contains(&range) || !(0.75..=1.25).contains(&personality.register) {
                return Err("--range must be 0.5..3 and --register 0.75..1.25".into());
            }
            let (input, rate) = read_wav(Path::new(positional[0]))?;
            let patch = capture_gesture(&input, rate, 330. * personality.register, range)?;
            let mut pe =
                PatchEngine::new(patch, None, Modifier::NONE, config.sample_rate, config.seed)
                    .map_err(|e| format!("captured gesture invalid: {e:?}"))?;
            let mut samples = vec![0i16; pe.total_samples()];
            pe.fill(&mut samples);
            for s in &mut samples {
                *s = (*s as f32 * PREVIEW_GAIN) as i16;
            }
            wav(Path::new(positional[1]), &samples, config.sample_rate)?;
            stats("capture", &samples, config.sample_rate);
            if let Some(path) = spec_out {
                let rows: Vec<String> = patch
                    .knots()
                    .iter()
                    .map(|k| {
                        format!(
                            "    {{\"ms\": {:.1}, \"hz\": {:.1}, \"pressure\": {:.3}, \"openness\": {:.3}}}",
                            k.ms, k.hz, k.pressure, k.openness
                        )
                    })
                    .collect();
                let json = format!(
                    "{{\n  \"spec\": \"{}\",\n  \"gain\": {:.2},\n  \"knots\": [\n{}\n  ]\n}}\n",
                    patch,
                    patch.gain,
                    rows.join(",\n")
                );
                fs::write(path, json)?;
            }
            Ok(())
        }
        "bench" if positional.is_empty() => bench(config),
        _ => Err("invalid command or arguments; use --help".into()),
    }
}

/// 16-bit PCM WAV, any rate; channels are averaged.
fn read_wav(path: &Path) -> Result<(Vec<f32>, u32)> {
    let bytes = fs::read(path)?;
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("expected a RIFF/WAVE file".into());
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at =
        |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let (mut channels, mut rate, mut i) = (0usize, 0u32, 12);
    while i + 8 <= bytes.len() {
        let size = u32_at(i + 4) as usize;
        let body = i + 8;
        if body + size > bytes.len() {
            return Err("truncated WAV chunk".into());
        }
        if &bytes[i..i + 4] == b"fmt " && size >= 16 {
            if u16_at(body) != 1 || u16_at(body + 14) != 16 {
                return Err("expected 16-bit PCM WAV".into());
            }
            channels = u16_at(body + 2) as usize;
            rate = u32_at(body + 4);
        } else if &bytes[i..i + 4] == b"data" {
            if channels == 0 || !(8_000..=96_000).contains(&rate) {
                return Err("WAV format chunk missing or unsupported rate".into());
            }
            let frames = bytes[body..body + size].chunks_exact(2 * channels);
            let samples = frames
                .map(|f| {
                    f.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&c| i16::from_le_bytes(c) as f32)
                        .sum::<f32>()
                        / (channels as f32 * 32768.)
                })
                .collect();
            return Ok((samples, rate));
        }
        i = body + size + (size & 1);
    }
    Err("WAV has no data chunk".into())
}

/// A performance at 10 ms: held pitch (semitones re 440), voiced pressure, raw level
/// (0..1 of the loudest frame) and the voiced median pitch. Pitch by YIN.
type Track = (Vec<f32>, Vec<f32>, Vec<f32>, f32);

fn track(input: &[f32], rate: u32) -> Result<Track> {
    let rate_f = rate as f32;
    let hop = (rate / 100) as usize; // 10 ms
    let window = (rate_f * 0.03) as usize;
    let (min_lag, max_lag) = ((rate_f / 1000.) as usize, (rate_f / 70.) as usize);
    // shortcut: anything longer than 8 s is ignored; sounds are short.
    let input = &input[..input.len().min(8 * rate as usize)];
    let mut frames = Vec::new(); // (semitones re 440 or NaN if unvoiced, 30 ms rms, 10 ms level)
    let mut start = 0;
    while start + window + max_lag <= input.len() {
        let x = &input[start..start + window + max_lag];
        let rms = (x[..window].iter().map(|v| v * v).sum::<f32>() / window as f32).sqrt();
        // Level over just this 10 ms hop: 30 ms smears ~12 Hz breath pulses away.
        let level = (x[..hop].iter().map(|v| v * v).sum::<f32>() / hop as f32).sqrt();
        let mut d = vec![0f32; max_lag + 1];
        for (lag, slot) in d.iter_mut().enumerate().skip(1) {
            *slot = (0..window).map(|j| (x[j] - x[j + lag]).powi(2)).sum();
        }
        let (mut sum, mut pitch) = (0., f32::NAN);
        for lag in 1..=max_lag {
            sum += d[lag];
            let norm = d[lag] * lag as f32 / sum.max(1e-9);
            if lag >= min_lag && norm < 0.2 {
                let mut best = lag;
                while best < max_lag && d[best + 1] < d[best] {
                    best += 1;
                }
                pitch = 12. * (rate_f / best as f32 / 440.).log2();
                break;
            }
        }
        frames.push((pitch, rms, level));
        start += hop;
    }
    let loudest = frames.iter().map(|f| f.1).fold(0., f32::max);
    if loudest < 1e-3 {
        return Err("recording is silent".into());
    }
    let pressure: Vec<f32> = frames
        .iter()
        .map(|&(st, rms, _)| {
            let level = rms / loudest;
            if st.is_nan() || level < 0.12 {
                0.
            } else {
                level.powf(0.7)
            }
        })
        .collect();
    let mut voiced: Vec<f32> = frames
        .iter()
        .zip(&pressure)
        .filter(|f| *f.1 > 0.)
        .map(|f| f.0.0)
        .collect();
    if voiced.len() < 6 {
        return Err("no clear pitched sound; hum or babble a little louder".into());
    }
    voiced.sort_by(f32::total_cmp);
    let median = voiced[voiced.len() / 2];
    // 5-frame median removes octave blips; unvoiced frames hold the nearest pitch.
    let mut semis: Vec<f32> = (0..frames.len())
        .map(|i| {
            let mut w: Vec<f32> = frames[i.saturating_sub(2)..(i + 3).min(frames.len())]
                .iter()
                .zip(&pressure[i.saturating_sub(2)..(i + 3).min(frames.len())])
                .filter(|f| *f.1 > 0.)
                .map(|f| f.0.0)
                .collect();
            w.sort_by(f32::total_cmp);
            w.get(w.len() / 2).copied().unwrap_or(f32::NAN)
        })
        .collect();
    let mut last = median;
    for s in semis.iter_mut() {
        if s.is_nan() { *s = last } else { last = *s }
    }
    let loudest_level = frames.iter().map(|f| f.2).fold(0., f32::max);
    let levels = frames.iter().map(|f| f.2 / loudest_level).collect();
    Ok((semis, pressure, levels, median))
}

/// Hum/babble → Poppy contour. The human median maps to `root` and intervals are
/// widened by `range` (droid exaggeration); simplified to at most 16 gestures.
fn hum(input: &[f32], rate: u32, root: f32, range: f32) -> Result<Vec<Key>> {
    let (semis, pressure, _, median) = track(input, rate)?;
    let to_hz = |st: f32| (root * 2f32.powf((st - median) * range / 12.)).clamp(85., 1800.);
    // Voiced runs of at least 60 ms; each run starts and ends silent.
    let mut runs = Vec::new();
    let mut i = 0;
    while i < pressure.len() {
        if pressure[i] == 0. {
            i += 1;
            continue;
        }
        let s = i;
        while i < pressure.len() && pressure[i] > 0. {
            i += 1;
        }
        if i - s >= 6 {
            runs.push((s.saturating_sub(1), i.min(pressure.len() - 1)));
        }
    }
    // Ramer–Douglas–Peucker in (semitone, pressure) space; loosen until it fits.
    let mut tolerance = 0.5;
    loop {
        let mut keys = Vec::new();
        for &(s, e) in &runs {
            let point = |j: usize| (semis[j], if j == s || j == e { 0. } else { pressure[j] });
            let mut kept = vec![s, e];
            simplify(&point, s, e, tolerance, &mut kept);
            kept.sort_unstable();
            // Runs separated by one frame share it; keep times strictly increasing.
            if let Some(&first) = kept.first()
                && keys
                    .last()
                    .is_some_and(|k: &Key| k.ms >= first as f32 * 10.)
            {
                kept.remove(0);
            }
            keys.extend(kept.into_iter().map(|j| Key {
                ms: j as f32 * 10.,
                hz: to_hz(semis[j]),
                pressure: point(j).1,
            }));
        }
        if keys.len() <= MAX_KNOTS || tolerance > 64. {
            if keys.len() > MAX_KNOTS {
                return Err("too many separate sounds; try fewer syllables".into());
            }
            return Ok(keys);
        }
        tolerance *= 1.4;
    }
}

fn simplify(
    point: &dyn Fn(usize) -> (f32, f32),
    s: usize,
    e: usize,
    tolerance: f32,
    kept: &mut Vec<usize>,
) {
    let (a, b) = (point(s), point(e));
    let mut worst = (0., s);
    for j in s + 1..e {
        let t = (j - s) as f32 / (e - s) as f32;
        let p = point(j);
        // One semitone of pitch error weighs like 0.1 of pressure.
        let err =
            ((p.0 - a.0 - t * (b.0 - a.0)).abs()).max((p.1 - a.1 - t * (b.1 - a.1)).abs() * 10.);
        if err > worst.0 {
            worst = (err, j);
        }
    }
    if worst.0 > tolerance {
        kept.push(worst.1);
        simplify(point, s, worst.1, tolerance, kept);
        simplify(point, worst.1, e, tolerance, kept);
    }
}

fn frame_brightness(slice: &[f32]) -> f32 {
    if slice.len() < 2 {
        return 0.3;
    }
    let rms = (slice.iter().map(|v| v * v).sum::<f32>() / slice.len() as f32).sqrt();
    if rms < 1e-5 {
        return 0.25;
    }
    let diff_sq: f32 = slice.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    let diff_rms = (diff_sq / (slice.len() - 1) as f32).sqrt();
    (diff_rms / (rms * 1.414 + 1e-6)).clamp(0.0, 1.2)
}

/// Vocal micro-cue capture: extracts up to 6 Poppy vocal landmarks (`CuePatch`)
/// from a 1- or 2-syllable hum, murmur, or whistle, preserving real silent gaps.
fn capture_gesture(input: &[f32], rate: u32, root: f32, range: f32) -> Result<CuePatch> {
    let input = &input[..input.len().min(4 * rate as usize)];
    let (semis, pressure, _, median) = track(input, rate)?;
    let mut runs = Vec::new();
    let mut i = 0;
    while i < pressure.len() {
        if pressure[i] == 0. {
            i += 1;
            continue;
        }
        let s = i;
        let mut e_sum = 0.0f32;
        while i < pressure.len() && pressure[i] > 0. {
            e_sum += pressure[i];
            i += 1;
        }
        if i - s >= 6 {
            runs.push((s.saturating_sub(1), i.min(pressure.len() - 1), e_sum));
        }
    }
    if runs.is_empty() {
        return Err("no clear vocal gesture; hum or whistle a short 1–2 syllable cue".into());
    }
    if runs.len() > 2 {
        runs.sort_by(|a, b| b.2.total_cmp(&a.2));
        runs.truncate(2);
        runs.sort_by_key(|r| r.0);
    }
    let hop = (rate / 100) as usize;
    let to_hz = |st: f32| (root * 2f32.powf((st - median) * range / 12.)).clamp(95., 1600.);
    let bright_at = |j: usize| {
        let st = (j * hop).min(input.len());
        let en = ((j + 1) * hop).min(input.len());
        frame_brightness(&input[st..en])
    };

    let mut raw_knots: Vec<CueKnot> = Vec::new();
    if runs.len() == 2 {
        for (ri, &(s, e, _)) in runs.iter().enumerate() {
            let mut pk = s + 1;
            for j in s + 1..e {
                if pressure[j] > pressure[pk] {
                    pk = j;
                }
            }
            let mut s_ms = s as f32 * 10.0;
            if ri == 1
                && let Some(prev) = raw_knots.last()
                && s_ms <= prev.ms + 12.0
            {
                s_ms = prev.ms + 18.0;
            }
            let pk_ms = (pk as f32 * 10.0).max(s_ms + 8.0);
            let e_ms = (e as f32 * 10.0).max(pk_ms + 12.0);
            let pk_hf = bright_at(pk);
            let hz_pk = to_hz(semis[pk]);
            let opn_pk = (0.24 + 0.45 * pressure[pk] + 0.22 * (hz_pk / 380.0 - 0.7) + 0.28 * pk_hf)
                .clamp(0.14, 0.94);
            raw_knots.push(CueKnot::new(s_ms, to_hz(semis[s]), 0.0, 0.22));
            raw_knots.push(CueKnot::new(
                pk_ms,
                hz_pk,
                pressure[pk].clamp(0.25, 0.92),
                opn_pk,
            ));
            raw_knots.push(CueKnot::new(
                e_ms,
                to_hz(semis[e]),
                0.0,
                (opn_pk * 0.7).clamp(0.12, 0.85),
            ));
        }
    } else {
        let (s, e, _) = runs[0];
        let point = |j: usize| (semis[j], if j == s || j == e { 0. } else { pressure[j] });
        let mut tol = 0.5f32;
        let kept = loop {
            let mut k = vec![s, e];
            simplify(&point, s, e, tol, &mut k);
            k.sort_unstable();
            if k.len() <= MAX_CUE_KNOTS || tol > 64.0 {
                while k.len() > MAX_CUE_KNOTS {
                    k.remove(k.len() / 2);
                }
                break k;
            }
            tol *= 1.45;
        };
        for (idx, &j) in kept.iter().enumerate() {
            let prs = if idx == 0 || idx + 1 == kept.len() {
                0.0
            } else {
                pressure[j].clamp(0.18, 0.92)
            };
            let hz = to_hz(semis[j]);
            let hf = bright_at(j);
            let opn = (0.20 + 0.46 * prs + 0.22 * (hz / 380.0 - 0.7) + 0.25 * hf).clamp(0.12, 0.94);
            raw_knots.push(CueKnot::new(j as f32 * 10.0, hz, prs, opn));
        }
    }

    let base_ms = raw_knots[0].ms;
    for k in &mut raw_knots {
        k.ms -= base_ms;
    }
    let span_ms = raw_knots.last().map_or(1.0, |k| k.ms).max(1.0);
    if span_ms > 650.0 {
        let scale = 650.0 / span_ms;
        for k in &mut raw_knots {
            k.ms *= scale;
        }
    }
    for i in 1..raw_knots.len() {
        if raw_knots[i].ms <= raw_knots[i - 1].ms + 2.0 {
            raw_knots[i].ms = raw_knots[i - 1].ms + 3.0;
        }
    }
    let patch = CuePatch::from_knots(&raw_knots, 0.60);
    if !patch.valid() {
        return Err("captured hum did not form a valid micro-cue".into());
    }
    Ok(patch)
}

#[derive(Clone, Copy)]
enum SceneAction {
    Event(Event),
    Tutor(TutorCue),
    Patch(CuePatch),
    Focus(bool),
}

/// "0 wake, 2500 touched, 4000 step-done" → timed actions, in order, at most 60 s.
fn scene(script: &str, cues_bank: &str) -> Result<Vec<(u32, SceneAction)>> {
    let mut events = Vec::new();
    for item in script.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (at, name) = item
            .split_once(' ')
            .ok_or("each event is \"<ms> <name>\"")?;
        let at: u32 = at.parse().map_err(|_| format!("bad time in \"{item}\""))?;
        let tok = name.trim();
        let action = if let Some(ev) = Event::parse(tok) {
            SceneAction::Event(ev)
        } else if tok == "focus-on" {
            SceneAction::Focus(true)
        } else if tok == "focus-off" {
            SceneAction::Focus(false)
        } else if let Some(tc) = TutorCue::parse(tok) {
            SceneAction::Tutor(tc)
        } else if let Some(p) = lookup_cue_patch(cues_bank, tok) {
            SceneAction::Patch(p)
        } else {
            return Err(format!("unknown scene event or cue \"{tok}\"").into());
        };
        if at > 60_000 || events.last().is_some_and(|&(t, _)| at < t) {
            return Err("times must be in order and at most 60000 ms".into());
        }
        events.push((at, action));
    }
    if events.is_empty() {
        return Err("empty scene".into());
    }
    Ok(events)
}
