//! Renders a candidate bake-off for Thinking ("HMMMmm…"), Goodnight (going off),
//! and HeadShake so Simon can compare prosodic & acoustic tradeoffs side by side.
//! Run with: `cargo run --release --example candidates`
use r2d2_audio::{Config, Contour, Engine, Knot};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
};

const RATE: u32 = 48_000;
const PREVIEW_GAIN: f32 = 0.35;

struct Candidate {
    group: &'static str,
    id: &'static str,
    title: &'static str,
    prosody: &'static str,
    tradeoff: &'static str,
    knots: &'static [(f32, f32, f32, f32, f32)],
    level: f32,
    pulse_depth: f32,
    pulse_skew: f32,
    vibrato_depth: f32,
    breath: f32,
}

const CANDIDATES: &[Candidate] = &[
    // =========================================================================
    // THINKING ("HMMMmm…")
    // =========================================================================
    Candidate {
        group: "Thinking (“HMMMmm…”)",
        id: "think-a-hmm",
        title: "A · Classic “HMMMmm…”",
        prosody: "Starts focused at 255 Hz, swells warmly, then settles down to 205 Hz with soft breath.",
        tradeoff: "Instantly reads as human contemplation; slightly more present than a flat murmur.",
        knots: &[
            (0., 235., 0., 0.12, 8.0),
            (110., 260., 0.78, 0.28, 9.5),
            (380., 245., 0.68, 0.22, 9.0),
            (720., 220., 0.46, 0.14, 7.5),
            (980., 202., 0., 0.08, 6.0),
        ],
        level: 0.72,
        pulse_depth: 0.68,
        pulse_skew: 0.75,
        vibrato_depth: 0.020,
        breath: 0.016,
    },
    Candidate {
        group: "Thinking (“HMMMmm…”)",
        id: "think-b-double",
        title: "B · Double-beat “hm-hmm…”",
        prosody: "Short soft pickup (“hm-”) into a longer warm held hum (“-hmm…”).",
        tradeoff: "Feels actively mulling something over; busier if repeated many times during a long wait.",
        knots: &[
            (0., 210., 0., 0.10, 8.0),
            (85., 232., 0.62, 0.24, 10.0),
            (180., 218., 0., 0.14, 8.0),
            (260., 225., 0., 0.14, 8.0),
            (400., 258., 0.74, 0.30, 9.5),
            (740., 236., 0.52, 0.18, 8.0),
            (980., 212., 0., 0.08, 6.0),
        ],
        level: 0.72,
        pulse_depth: 0.65,
        pulse_skew: 0.72,
        vibrato_depth: 0.018,
        breath: 0.015,
    },
    Candidate {
        group: "Thinking (“HMMMmm…”)",
        id: "think-c-wonder",
        title: "C · Curious “hmm?…”",
        prosody: "Gentle mid-syllable lift (215 → 270 Hz) that settles softly instead of falling.",
        tradeoff: "Sounds engaged and inquisitive; risks reading slightly like a question if played alone.",
        knots: &[
            (0., 215., 0., 0.15, 7.5),
            (160., 225., 0.68, 0.28, 9.0),
            (460., 272., 0.72, 0.48, 10.5),
            (760., 262., 0.44, 0.36, 8.5),
            (960., 248., 0., 0.22, 6.5),
        ],
        level: 0.70,
        pulse_depth: 0.62,
        pulse_skew: 0.68,
        vibrato_depth: 0.020,
        breath: 0.014,
    },
    Candidate {
        group: "Thinking (“HMMMmm…”)",
        id: "think-d-purr",
        title: "D · Cozy creature purr (“mrrr-mm…”)",
        prosody: "Lower register (165–200 Hz) with deeper, warm breath-packet flutter.",
        tradeoff: "Very alive, physical, and endearing; less crisp on tiny speakers at low volume.",
        knots: &[
            (0., 168., 0., 0.06, 11.0),
            (180., 196., 0.76, 0.22, 13.5),
            (520., 188., 0.64, 0.18, 12.5),
            (840., 172., 0.38, 0.10, 10.0),
            (1080., 160., 0., 0.04, 8.0),
        ],
        level: 0.78,
        pulse_depth: 0.90,
        pulse_skew: 0.80,
        vibrato_depth: 0.024,
        breath: 0.018,
    },
    Candidate {
        group: "Thinking (“HMMMmm…”)",
        id: "think-e-minimal",
        title: "E · Minimalist quiet pulse",
        prosody: "Ultra-soft, steady, warm single breath (~720 ms), barely moving in pitch.",
        tradeoff: "Zero distraction during long tool calls; least personality on its own.",
        knots: &[
            (0., 220., 0., 0.18, 6.0),
            (180., 228., 0.48, 0.26, 7.0),
            (500., 222., 0.40, 0.22, 6.5),
            (720., 214., 0., 0.12, 5.0),
        ],
        level: 0.60,
        pulse_depth: 0.50,
        pulse_skew: 0.70,
        vibrato_depth: 0.012,
        breath: 0.012,
    },
    // =========================================================================
    // GOODNIGHT / SLEEP (turning itself off after being idle)
    // =========================================================================
    Candidate {
        group: "Goodnight / Sleep (going off)",
        id: "night-a-goodnight",
        title: "A · Warm “good-night~” (minor third)",
        prosody: "Two warm syllables stepping down a universal minor third (385 → 320 → 265 Hz).",
        tradeoff: "Immediately recognizable worldwide as friendly farewell; clearly awake right before off.",
        knots: &[
            (0., 340., 0., 0.40, 9.0),
            (120., 385., 0.82, 0.65, 10.0),
            (290., 368., 0.58, 0.55, 8.5),
            (380., 342., 0., 0.40, 7.0),
            (470., 325., 0., 0.40, 7.0),
            (600., 320., 0.76, 0.48, 6.5),
            (840., 290., 0.42, 0.26, 5.0),
            (1080., 258., 0., 0.10, 3.5),
        ],
        level: 0.84,
        pulse_depth: 0.72,
        pulse_skew: 0.78,
        vibrato_depth: 0.022,
        breath: 0.016,
    },
    Candidate {
        group: "Goodnight / Sleep (going off)",
        id: "night-b-cozy",
        title: "B · Sleepy “night-night~” (soft exhale)",
        prosody: "Lower, softer, slower two-syllable settle (295 → 235 → 185 Hz) with warm breathy fade.",
        tradeoff: "Feels genuinely drowsy and cozy when powering down after idle; quieter in a noisy room.",
        knots: &[
            (0., 265., 0., 0.20, 7.0),
            (160., 295., 0.72, 0.36, 7.8),
            (380., 270., 0.44, 0.25, 6.5),
            (490., 248., 0., 0.18, 5.5),
            (610., 238., 0., 0.18, 5.5),
            (780., 230., 0.62, 0.22, 5.0),
            (1080., 200., 0.30, 0.10, 4.0),
            (1360., 178., 0., 0.04, 3.0),
        ],
        level: 0.78,
        pulse_depth: 0.80,
        pulse_skew: 0.84,
        vibrato_depth: 0.024,
        breath: 0.020,
    },
    Candidate {
        group: "Goodnight / Sleep (going off)",
        id: "night-c-lullaby",
        title: "C · Lullaby triad (sol → mi → do)",
        prosody: "Three gentle musical notes stepping down a major triad (440 → 350 → 293 Hz), clear and sweet.",
        tradeoff: "Unmistakable musical closure / bedtime chime; slightly more melodic/toy-like than vocal.",
        knots: &[
            (0., 430., 0., 0.65, 5.0),
            (110., 445., 0.78, 0.88, 5.0),
            (280., 435., 0., 0.75, 4.0),
            (340., 355., 0., 0.60, 4.5),
            (460., 352., 0.74, 0.78, 4.5),
            (640., 342., 0., 0.62, 4.0),
            (710., 295., 0., 0.45, 4.0),
            (850., 292., 0.68, 0.55, 4.0),
            (1180., 278., 0., 0.20, 3.0),
        ],
        level: 0.84,
        pulse_depth: 0.42,
        pulse_skew: 0.65,
        vibrato_depth: 0.016,
        breath: 0.010,
    },
    Candidate {
        group: "Goodnight / Sleep (going off)",
        id: "night-d-yawn-off",
        title: "D · Mini-yawn into sleep",
        prosody: "Small sleepy upward stretch (190 → 310 Hz) that melts smoothly downward to rest (165 Hz).",
        tradeoff: "Super expressive and creature-like (“I'm nodding off”); longer (~1.45 s).",
        knots: &[
            (0., 185., 0., 0.05, 8.0),
            (180., 230., 0.78, 0.25, 9.5),
            (440., 315., 0.86, 0.68, 12.0),
            (680., 285., 0.42, 0.35, 9.5),
            (960., 220., 0.62, 0.20, 7.5),
            (1240., 180., 0.24, 0.08, 5.0),
            (1460., 162., 0., 0.02, 3.5),
        ],
        level: 0.82,
        pulse_depth: 0.88,
        pulse_skew: 0.85,
        vibrato_depth: 0.025,
        breath: 0.018,
    },
    Candidate {
        group: "Goodnight / Sleep (going off)",
        id: "night-e-quick",
        title: "E · Quick gentle “bye~”",
        prosody: "Single warm descending glide (340 → 235 Hz, ~680 ms), clean and respectful.",
        tradeoff: "Fast and unobtrusive when turning off; less iconic than a two-syllable goodnight.",
        knots: &[
            (0., 325., 0., 0.38, 8.0),
            (130., 348., 0.78, 0.58, 9.0),
            (420., 272., 0.48, 0.32, 6.5),
            (680., 228., 0., 0.12, 4.0),
        ],
        level: 0.80,
        pulse_depth: 0.65,
        pulse_skew: 0.75,
        vibrato_depth: 0.020,
        breath: 0.015,
    },
    // =========================================================================
    // HEAD SHAKE ("uh-uh / mm-mm")
    // =========================================================================
    Candidate {
        group: "HeadShake (“uh-uh / nope”)",
        id: "shake-a-uhuh",
        title: "A · Crisp two-beat “uh-uh”",
        prosody: "Universal two-syllable descending refusal (350 Hz → brief breath → 258 → 205 Hz).",
        tradeoff: "Instantly readable worldwide as “nope / uh-uh”; slightly conversational vs purely physical.",
        knots: &[
            (0., 315., 0., 0.25, 15.),
            (70., 350., 0.88, 0.42, 19.),
            (145., 310., 0.42, 0.30, 15.),
            (190., 290., 0., 0.22, 12.),
            (250., 270., 0., 0.22, 12.),
            (330., 258., 0.84, 0.30, 16.),
            (440., 225., 0.40, 0.18, 11.),
            (520., 205., 0., 0.10, 7.),
        ],
        level: 0.88,
        pulse_depth: 0.82,
        pulse_skew: 0.50,
        vibrato_depth: 0.020,
        breath: 0.014,
    },
    Candidate {
        group: "HeadShake (“uh-uh / nope”)",
        id: "shake-b-playful",
        title: "B · Playful 3-beat “no-no-no”",
        prosody: "Three quick cheeky bounces stepping down (390 → 315 → 250 Hz).",
        tradeoff: "Super playful and expressive; takes a touch longer (~640 ms).",
        knots: &[
            (0., 350., 0., 0.30, 16.),
            (65., 395., 0.86, 0.50, 20.),
            (140., 340., 0., 0.30, 14.),
            (190., 305., 0., 0.28, 14.),
            (265., 330., 0.84, 0.42, 18.),
            (340., 280., 0., 0.25, 13.),
            (395., 255., 0., 0.22, 12.),
            (485., 255., 0.78, 0.26, 15.),
            (630., 210., 0., 0.12, 8.),
        ],
        level: 0.88,
        pulse_depth: 0.80,
        pulse_skew: 0.50,
        vibrato_depth: 0.020,
        breath: 0.014,
    },
    Candidate {
        group: "HeadShake (“uh-uh / nope”)",
        id: "shake-c-rattle",
        title: "C · Physical quick head-rattle",
        prosody: "Fast lateral oscillation (410 ↔ 260 Hz) like shaking water off / brushing something off.",
        tradeoff: "Feels very physical and kinetic; less like a spoken “no”.",
        knots: &[
            (0., 290., 0., 0.22, 18.),
            (65., 415., 0.88, 0.45, 24.),
            (130., 265., 0.55, 0.22, 20.),
            (205., 425., 0.90, 0.48, 25.),
            (275., 255., 0.48, 0.20, 18.),
            (345., 365., 0.70, 0.35, 20.),
            (460., 230., 0., 0.12, 10.),
        ],
        level: 0.90,
        pulse_depth: 0.88,
        pulse_skew: 0.42,
        vibrato_depth: 0.022,
        breath: 0.015,
    },
];

fn build_contour(c: &Candidate, seed: u32) -> Contour {
    let mut out = Contour::new();
    out.level = c.level;
    out.pulse_depth = c.pulse_depth;
    out.pulse_skew = c.pulse_skew;
    out.vibrato_depth = c.vibrato_depth;
    out.breath = c.breath;
    // Simple deterministic variation for preview takes (seed 1 = nominal).
    let mut s = seed.wrapping_add(0x9e37_79b9);
    let mut next = || {
        s = (s ^ (s >> 16)).wrapping_mul(0x85eb_ca6b);
        s = (s ^ (s >> 13)).wrapping_mul(0xc2b2_ae35);
        s ^= s >> 16;
        (s >> 8) as f32 * (2.0 / 16_777_215.0) - 1.0
    };
    let vary = if seed == 1 { 0. } else { 1. };
    let reg = 1.0 + vary * 0.15 * next();
    let span = (1.0 + vary * 0.32 * next()).clamp(0.68, 1.42);
    let tempo = 1.0 + vary * 0.18 * next();
    let open_shift = vary * 0.18 * next();
    let root = c.knots[0].1;
    out.vibrato_hz = 6.0 + vary * 1.2 * next();
    for &(ms, hz, pressure, open, pulse) in c.knots {
        let shaped = 1.0 + span * (hz / root - 1.0);
        let h = (root * reg * shaped.max(0.4) * (1.0 + vary * 0.04 * next())).clamp(80., 2200.);
        let o = (open + open_shift).clamp(0., 1.);
        let p = (pulse * (1.0 + vary * 0.15 * next())).clamp(0., 38.);
        out.push(Knot::new(ms * tempo, h, pressure, o, p)).unwrap();
    }
    out
}

fn render_wav(path: &Path, contour: Contour, seed: u32) {
    let mut engine = Engine::new(
        contour,
        Config {
            sample_rate: RATE,
            seed,
            ..Config::default()
        },
    )
    .unwrap();
    let mut pcm = vec![0i16; engine.total_samples()];
    engine.fill(&mut pcm);
    for s in &mut pcm {
        *s = (*s as f32 * PREVIEW_GAIN) as i16;
    }
    let size = (pcm.len() * 2) as u32;
    let mut out = BufWriter::new(File::create(path).unwrap());
    out.write_all(b"RIFF").unwrap();
    out.write_all(&(36 + size).to_le_bytes()).unwrap();
    out.write_all(b"WAVEfmt ").unwrap();
    out.write_all(&16u32.to_le_bytes()).unwrap();
    out.write_all(&1u16.to_le_bytes()).unwrap();
    out.write_all(&1u16.to_le_bytes()).unwrap();
    out.write_all(&RATE.to_le_bytes()).unwrap();
    out.write_all(&(RATE * 2).to_le_bytes()).unwrap();
    out.write_all(&2u16.to_le_bytes()).unwrap();
    out.write_all(&16u16.to_le_bytes()).unwrap();
    out.write_all(b"data").unwrap();
    out.write_all(&size.to_le_bytes()).unwrap();
    for s in pcm {
        out.write_all(&s.to_le_bytes()).unwrap();
    }
}

fn main() {
    let dir = Path::new("output/candidates");
    fs::create_dir_all(dir).unwrap();
    let mut sections = String::new();
    let mut current_group = "";
    for c in CANDIDATES {
        if c.group != current_group {
            if !current_group.is_empty() {
                sections.push_str("</div>");
            }
            sections.push_str(&format!("<h2>{}</h2><div class='grid'>", c.group));
            current_group = c.group;
        }
        let mut players = String::new();
        for (label, seed) in [("Nominal", 1), ("Var 1", 7), ("Var 2", 23)] {
            let fname = format!("{}-s{}.wav", c.id, seed);
            render_wav(&dir.join(&fname), build_contour(c, seed), seed);
            players.push_str(&format!(
                "<div class='take'><small>{label}</small><audio controls preload='none' src='{fname}'></audio></div>"
            ));
        }
        sections.push_str(&format!(
            "<div class='card'><h3>{}</h3><p class='prosody'>{}</p><p class='tradeoff'><b>Tradeoff:</b> {}</p><div class='takes'>{}</div></div>",
            c.title, c.prosody, c.tradeoff, players
        ));
    }
    sections.push_str("</div>");

    let html = format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><title>Poppy · Universal Candidates Bake-off</title>
<style>
body{{font:15px system-ui;background:#0f1719;color:#e4f0ec;max-width:1100px;margin:40px auto;padding:0 20px}}
h1{{font-size:32px;letter-spacing:-1px}}h2{{margin-top:42px;color:#9cd8c8;border-bottom:1px solid #26383a;padding-bottom:8px}}
h3{{margin:0 0 8px;font-size:17px;color:#f1f8f6}}
p{{margin:6px 0;font-size:13px;line-height:1.55}}.prosody{{color:#c8ddd7}}.tradeoff{{color:#93aba5}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:16px;margin-top:16px}}
.card{{border:1px solid #26383a;background:#142023;padding:16px;border-radius:8px}}
.takes{{display:flex;flex-direction:column;gap:8px;margin-top:12px}}
.take small{{display:block;font-size:11px;color:#8fa8a2;margin-bottom:3px}}
audio{{width:100%;height:34px}}
a{{color:#92dcca}}
</style>
<h1>Poppy · Thinking, Goodnight &amp; HeadShake Candidates</h1>
<p class="prosody">Each candidate explores a different universal human prosody contour &amp; acoustic tradeoff, rendered with nominal + 2 live variations. Pick your favourites (or mix elements) and I'll wire them straight into <code>src/compose.rs</code>.</p>
<p><a href="/hum">Direct &amp; Record your own →</a> · <a href="/creature">Creature scenes</a> · <a href="/audition">Lean audition</a></p>
{sections}
</html>"#
    );
    fs::write(dir.join("index.html"), html).unwrap();
    println!(
        "Wrote {} candidates to output/candidates/index.html",
        CANDIDATES.len()
    );
}
