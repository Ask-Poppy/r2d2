# Poppy procedural voice

A Rust prototype for a small robot with a recognizable nonverbal voice. Twelve
expressions, freely composed utterances and two touch cues are synthesized mathematically, sample by sample.
The target library is `no_std`, dependency-free and allocation-free. It embeds no
recordings and requires no runtime trigonometry library.

## Try it

```sh
python3 tools/studio.py
```

Open <http://127.0.0.1:8765>. Tap a pad to play its voice. Drag the angled
sliders alongside the cube to change **X pitch**, **Y texture** and **Z warble**.
Drag the grid to change two controls together; X/Y, X/Z and Y/Z select that plane.
Sliders also support arrow keys, Shift for larger steps, and Home/End for bounds.
Each pad remembers its tuning and take in this browser.

The small speech experiment is at <http://127.0.0.1:8765/speech>: choose “hello”,
“I'm Poppy”, “ready”, “yes” or “no”, adjust pitch, then generate/play/download a WAV.
`cargo run --release -- speak "hello" output/hello.wav` renders the same samples.
This experimental Rust source–filter branch uses authored phonemes, glottal pulses,
three moving formants and consonant noise. It uses no recordings or external TTS.
It follows the same allocation-free PCM streaming contract and preview gain as the
robot voices; pronunciation and voice quality still need listening acceptance.
The source/filter approach is described in [Klatt (1980)](https://www.fon.hum.uva.nl/david/ma_ssp/doc/Klatt-1980-JAS000971.pdf);
this is a small experiment, not an implementation of the full Klatt synthesizer.

**New take** varies the performance; **WAV** downloads the exact rendered audio.
**Settings** contains the seed, pace, saved settings export and references.
**Free expression** uses energy, inflection and duration. Click/thump use their
own two controls: pitch and level. Keys 1–9, Q/W/E play the named pads;
Space plays the selected sound and Escape stops it. No audio plays on page load.

**Hum to gesture** is at <http://127.0.0.1:8765/hum>. Record a hum or babble and the
Rust renderer performs it as Poppy. The same path runs from the CLI:
`cargo run --release -- hum in.wav out.wav --keys keys.json [--register 0.75..1.25 --range 0.5..3]`.
Pitch (YIN) and loudness become `Key { ms, hz, pressure }` points. The human median
maps to 330 Hz × register, intervals are widened by `--range`, and the contour is
simplified to at most 16 gestures. `Phrase::from_keys` is the `no_std` API that plays keys.

The audio-brand listening room is <http://127.0.0.1:8765/listen>: five unchanged
favourites, A/B comparisons with hidden version names, and short scenes to check
identity and repetition. Notes stay in the browser and can be exported with exact
source/audio hashes, seed, level mode and A/B assignments. The reviewed deck is a
frozen comparison; the live studio contains subsequent selections/refinements.
`python3 tools/brand_audition.py --out output/next-brand-audition` builds a new
deck from `output/before-brand`. The builder refuses to overwrite a reviewed deck.
`cargo test --test locked` pins the approved device sounds (the five favourites,
waiting and both touch cues) to the firmware's bytes; see `tests/locked.rs`.
`tools/verify_brand.py` pins the older desktop renders and now fails by design. The first review preferred the previous ready and new
alarm, celebration and wrong; both curious and happy worked. Waiting is a fresh,
unapproved candidate after both reviewed versions were rejected.
The focused [waiting study](http://127.0.0.1:8765/waiting) compares three
anchor-derived alternatives with the rejected versions. Its selected candidate
transfers bored's full pressure/tone trajectory into a shorter, slightly higher,
quieter utterance with more upper-partial presence. Reproduce the analysis with
`uv run tools/analyze_waiting.py`.

The studio runs the actual Rust renderer. JavaScript and Python do not synthesize
a different approximation. It binds only to localhost. Nothing plays on page load.
If already running, refresh the page after updates; existing audio players retain
their previous render until you play its pad again.

For a listening set with three deliveries per expression and a short character scene:

```sh
python3 tools/showcase.py
python3 tools/voice_range.py
```

Open <http://127.0.0.1:8765/showcase> or `output/showcase/index.html`. The 36 WAVs
and scene work offline; `manifest.json` records settings and source hashes.
The scene is authored to demonstrate expression, not autonomous emotion detection.
Open <http://127.0.0.1:8765/range> for an energy × inflection listening matrix
(18 takes) and before/after comparisons of all twelve expressions.

```sh
cargo run --release -- voice output/question.wav --energy 0.4 --inflection 1 --duration 820 --seed 42
cargo run --release -- say celebrate output/celebration.wav --intensity 0.85 --seed 42
cargo run --release -- say bored output/bored.wav --intensity 0.3
cargo run --release -- say wrong output/oops.wav --warmth 0.8 --register 0.95
cargo run --release -- cue touch-click output/click.wav
cargo run --release -- render yawn output/yawn.wav --warble 1.2 --pitch 0.95
cargo run --release -- demo           # all voices, both touch cues, static A/B page
python3 tools/references.py           # export comparison WAVs from sibling firmware
```

WAVs are 44.1 kHz, signed 16-bit mono by default, with the firmware's **35% SFX
scalar already applied**. The library returns source-level PCM before that scalar.
There is no per-file loudness normalization. `render`, `demo` and `cue` also accept
`--rate 48000` for testing; use 44100 with the current firmware's SFX path.

## The creature API

```rust
use r2d2_audio::{Creature, Event, Personality};

let mut poppy = Creature::new(42, Personality::default(), 48_000)?;
poppy.event(Event::Thinking, now_ms);   // holds, varied and gently fading
poppy.event(Event::Reply, now_ms);      // 5 ms fade, reply cue in the same block
let count = poppy.fill(&mut pcm);       // same contract as Engine::fill
```

`Creature` maps **event → act → energy → sound**. Wake is *hello*, touch is
*acknowledge*, listening is *listening*, thinking is *working* (held until the reply),
reply is a short *acknowledge*, error is *oops* and success is *got it*. *Engagement*
jumps on contact and decays over about a minute; it sets the energy, so a quiet moment
gets a steadier sound. A touch repeated within 2 s gets no sound at all: restraint,
not escalation. Poppy's sounds answer the person and the moment; they never express
needs of its own (`spark/spec/poppy-character-sheet.md`). Every take draws a fresh seed, so the same event never repeats twice in a row. One
`Engine` is rebuilt in place, so there is no heap and no second engine. `mind()` exposes
the state. Preview scenes at <http://127.0.0.1:8765/creature>, or from the CLI with
`cargo run --release -- scene out.wav "0 wake, 2500 touched, 4500 thinking, 9500 reply"`.

### Blind test (goal milestone 6)

`python3 tools/blind_test.py` renders 5 intents × 3 unreviewed seeds under opaque names,
plus 4 A/B pairs (today's device voice vs current). Listeners open
<http://127.0.0.1:8765/blind>, answer, and download a JSON file; put those files in
`output/blind-test/results/` and run `python3 tools/score_blind.py`. It counts only
listeners who say they have never heard Poppy; the pass bar is ≥ 5 listeners,
≥ 80% recognition and a majority preferring the new voice.

### Sounds from intent: act + energy

```rust
use r2d2_audio::{Act, Intent, Mood};
engine.reset_intent(Intent::new(Act::GotIt, 0.7), config)?;   // a fresh take each seed
engine.reset_intent(Intent::for_mood(Mood::Curious), config)?; // the engine's own "curious"
```

An `Act` is what the sound does in the conversation: hello, acknowledge, listening,
working, curious, got it, oops, alert or goodbye. *Energy* matches the moment to the
person: steady when they are nervous or focused, bright when they are excited. Each act
has an ending: oops and goodbye fall, curious rises, listening lifts a little, and got it
resolves upward on clear material. The generator builds every take from syllables of
the handmade sounds, transposed and timed, never two in a row from one source.
Yawn, sad, bored and shaken are character sounds for play (`Act::Play(mood)`: a story,
a game, a shared joke). Outside play they lend no material to other acts.
`r2d2 gen out.wav --act got-it --energy 0.7`, or `--as curious` for a sound we already have.

### Character file: new sounds without Rust

`poppy.character` is plain text, one performed take per line:
`touched: 180 222.9 0, 240 235 0.71, …` (ms, Hz, pressure). The library embeds it as
`r2d2_audio::CHARACTER`; `Creature::with_character(seed, personality, rate, CHARACTER)`
checks every line when it loads and parses one line in place when it is performed,
so the bank needs no RAM. An event with takes performs them, never the same one twice
in a row, varied a little. Events without takes keep
the built-in voice, so a comment-only file sounds exactly like today.
Hum at `/hum`, choose **Use for**, save, and the take plays in `/creature` scenes at once.
`cargo test` fails if a hand edit breaks the file. `python3 tools/sync_firmware.py
--check` reports whether the firmware's vendored copy matches this repo; without
`--check` it copies the library and character file across.

## The simple character API

```rust
use r2d2_audio::{Voice, Poppy};

let mut poppy = Poppy::new(42); // keep this instance across interactions
let mut voice = poppy.express(Voice {
    energy: 0.4,       // 0 sleepy .. 1 excited
    inflection: 1.0,   // -1 falling .. 1 questioning
    duration_ms: 820., // includes pauses; 300..3000 ms
}).unwrap();
let mut pcm = [0i16; 512];
while !voice.is_finished() {
    let count = voice.fill(&mut pcm);
    // Existing playback owner consumes &pcm[..count], applying SFX/user gain once.
}
// A subsequent express() call gives another deterministic performance.
```

`express` uses the shared vocal actions in [src/performer.rs](src/performer.rs).
Energy changes register, breath count, pulse speed, harmonic opening and emphasis.
Inflection shapes the overall direction and the ending. Duration sets the whole
utterance, including its uneven pauses (within per-segment sample rounding).
`take_voice(voice, seed)` repeats a take without advancing the sequence.

For named expressions, `poppy.speak(Mood::Curious, 0.5)` remains available.
Yawn, awake, shaken, sad and bored retain their approved contours and samples.
Six others use compact arrangements of shared vocal actions; waiting transforms
the approved bored trajectory while preserving its internal development.
No expression requires a recorded clip or a separate synthesis kernel.

`intensity` is 0–1: gentle → natural (0.5) → emphatic. It changes pitch slightly,
pace, harmonic colour and warble; it is not a volume control. `Poppy::take(mood,
intensity, seed)` reproduces a specific take without advancing the sequence.
`Poppy::with_personality(seed, Personality { register, warmth, liveliness })`
sets a persistent vocal identity. Defaults are `1.0`, `0.7`, `0.5`; accepted ranges
are 0.75–1.25, 0–1 and 0–1. Invalid requests do not advance the sequence.

The runnable [example](examples/character.rs) demonstrates streaming several
expressions without any sound-device dependency:

```sh
cargo run --example character
```

| Expression (`Mood`) | Character / purpose |
| --- | --- |
| `Awake` | A staggered waking swell, a pause, then a short greeting. |
| `Yawn` | Low rising pitch, staggered breath packets, two swells and a soft ending. |
| `Shaken` | Pulsed agitation, a real pause, then a short falling reply. |
| `Ready` | One warm 520 ms acknowledgement: here and listening. |
| `Curious` | A quiet hesitation grows through a fluttering rise into a clear question. |
| `Happy` | An immediate fluttering response, followed by one or two lighter chirps. |
| `Sad` | A falling sigh followed by a weaker breath, with colour closing down. |
| `Alarm` | A pressured high–low call, a pause, then a clear high reply. |
| `Celebrate` | Root/third/fifth/octave peaks move through flutter, chirp and a clear whistle. |
| `Wrong` | A gentle falling reply for “that didn't work.” |
| `Waiting` | Bored's complete staggered gesture, shortened with more upper detail; a new listening candidate. |
| `Bored` | One low exhale that catches and swells again; no automatic repetition. |

**Preserved favourites: yawn, awake, shaken, sad and bored.** The current versions
and seeded behaviour are pinned against `output/before-performer/`. The seven
other expressions have been rebuilt, and the free three-input generator now uses
the same vocal actions. Waiting and bored are one-shot expressions; the application
owns repetition, cooldowns, prioritization and when to stay quiet. Touch events
use `CueEngine`, independently of this voice/personality layer.

## How the sound is made

Yawn and shaken retain the control-point scores in [src/scores.rs](src/scores.rs).
Awake, sad and bored retain their exact composition arithmetic and random-number
sequence in [src/voice.rs](src/voice.rs). These are control parameters, not samples.

The seven rebuilt expressions and free inputs enter [src/performer.rs](src/performer.rs).
Six reusable actions—nod, gather, flutter, chirp, whistle and murmur—supply distinct
pressure, pitch, colour and pulse trajectories. A compact direction arranges these
actions into a response. Repeated `speak` and `express` calls advance a seeded
PRNG. There is no hidden clock or allocation.

Waiting reuses the approved bored composer's three-gesture trajectory through a
small control transform, retaining its changing colour and pressure. It does not
use a recording, add a renderer, or change the approved bored sound.

The nod preserves ready's preferred earlier contour and seeded performance.
Gather contains a pressure catch and renewed swell. Relative stress and a shared
bounded timing curve give the other actions a role within a phrase. See the
[listening decisions](docs/reference-analysis.md#audio-brand-direction-and-first-listening-decisions-30-october)
for the distinction between approved takes, ties and unresolved candidates.

The main equations in [src/lib.rs](src/lib.rs) are:

1. **Curves:** interpolate pitch/amplitude/rate landmarks with
   `s(u) = 3u² − 2u³`. Each gesture has start, middle and end values.
2. **Pitch:** `f[n] = contour[n] · pitch · (1 + depth · sin(2πv[n]))`.
   Depth is scaled by warble and capped at 0.15. Phase advances by `f[n]/fs`;
   using `sin(2π f(t) t)` directly would give the wrong instantaneous frequency.
3. **Tone:** `Σ a_k(t) sin(2πkφ)`, for harmonics 1–4, with optional quiet 5th/7th
   partials. Weights morph during a syllable. Character scales upper harmonics;
   the total weight is bounded to avoid clipping. High partials taper between
   0.40 and 0.48 times sample rate. This is not a strict bandlimit for modulation.
4. **Breath pulses:** a separate phase integrates the changing pulse rate.
   A squared raised sinusoid is blended with an asymmetric packet: a smooth
   attack over 16% of the cycle and a quadratic release over the remainder.
   Pulse depth controls trough level. This is separate from pitch vibrato.
5. **Air and resonance:** quiet high-passed seeded noise follows
   `h[n] = 0.85(h[n−1] + noise[n] − noise[n−1])`. Ready can leave a quiet previous
   pitch ringing through an upward inflection; its 120 ms decay uses
   `r[n+1] = r[n] / (1 + speed/(0.12fs))`, with a short smooth onset.
6. **Output:** amplitude curve × breath packet × voice, plus the quiet ring,
   with a fixed 0.7 source scalar and explicit edge fades. Joined score segments
   retain oscillator phases. Source amplitude is analytically bounded below 0.82.

The yawn's added **presence** follows
`clamp(0.13 − 0.00016 · f, 0.035, 0.11)` across its control points, split 70/30
between the 5th and 7th partials. This gives its low opening more audible upper
content without raising its fundamental or changing the staggered rhythm.
An A/B player in the studio retains the version before this clarity adjustment.

Intensity `I` maps to direct controls with `e = I − 0.5`:
`pitch = register(1 + 0.14e)`, `speed = 1 + 0.36e`,
`character = clamp(warmth + 0.16e, 0, 1)`,
`warble = clamp(0.5 + liveliness + 0.5e, 0, 2)`.
The caller still owns volume.

A host-generated, interpolated 1025-entry sine table costs 4100 bytes of read-only
storage. There is no runtime `sin`, `exp` or allocation in the target renderer.
There is **one voice renderer**. The unused FM/body/companion path and its controls
were removed. `Gesture::new` now starts with `Articulation::TONE`; an articulation
is always present. This is an intentional prototype API change: `fm_index`,
`fm_ratio`, `tremolo_hz`, `tremolo_depth` and `Option<Articulation>` are gone.
Pulse modulation lives in `Articulation`, without a second tremolo system.
The renderer refactor alone reproduced all 14 existing WAVs byte for byte.

### A small performer with contrasting vocal actions

A gather builds from a low warm sound into a fluttering swell. A flutter catches
and rebounds; a chirp opens quickly and falls away; a whistle holds a clearer core;
a murmur relaxes downward. Their two-to-four segments use the same renderer.
The longest current arrangement uses 12 of the 16 fixed gesture slots.

Pitch, pressure and colour follow different curves. Connected segments share
pitch, amplitude and harmonic endpoints, and oscillator phase. Gather/Flutter
use 0.90 pulse depth, Chirp/Whistle 0.20/0.24, and Murmur 0.70. A change of depth
happens only at zero pressure so it cannot abruptly cut an audible pulse.
Chirps and whistle attacks briefly reach above their target for more high-register
expression; those clear actions also have 50% more fifth/seventh-partial presence,
capped at 0.15. Their lower gathering body stays intact.
The colour vocabulary is the WARM/HOLLOW/ROUND/CLEAR set used in the approved
scores. The brighter legacy palette is retained only where needed to preserve
the three approved generated voices.

Each part has an action, pitch target, time weight and following pause weight.
Seeded variation adjusts the overall register, target, pressure and relative
timing. We normalize all time/pause weights to the requested phrase duration.
This keeps rhythm flexible without randomizing every note independently.

Alarm retains high–low–high peak targets at a 4:3 relationship. Celebration uses
root, third, fifth and octave targets (ratios 1, 1.259921, 1.498307, 2), embedded in
different vocal actions. These are generic musical shapes, not transcriptions
of a particular song or movie cue. No extra public controls are needed.

For free input, root register is `185 + 390 * energy` Hz. Inflection chooses a
falling murmur, level chirp or rising whistle ending and shifts its target by
`1 + 0.65 * inflection`. Higher energy adds a flutter and increases pulse speed;
duration scales the whole arrangement including pauses. Targets clamp to
85–1800 Hz before identity/vibrato. Family selection is discrete, not a promise
of continuous live morphing. All three inputs feed the same action compiler as
the rebuilt named expressions.

### Controlled audition and selection

Open <http://127.0.0.1:8765/trials> for all seven rebuilt sounds, three seeds each:
previous performance, a **tone-only change** with its pitch/timing/envelope held
fixed, and the **full rebuild**. The current studio uses the full rebuild. That
selection is based on the implemented vocal contrast and phrase structure, not
an unperformed listening study. The tone-only isolation is checked by a Rust test
in its archived build. Comparison playback can match active RMS or use original
engine levels; gated RMS reduces level bias but is not perceptual loudness matching.

```sh
python3 tools/performer_trials.py
uv run tools/analyze_performer_trials.py
uv run tools/diagnose_voice.py
```

The [original diagnosis](docs/reference-analysis.md#follow-up-why-the-new-voices-can-still-feel-lifeless-2026-10-30)
and [current comparison](output/performer-trials/comparison.png) document why the
rebuild changes both articulation and phrasing. The investigation's old controls
are archived under `output/before-performer/voice-diagnosis/`; current controls
are in `output/voice-diagnosis/`. Listening acceptance and target-speaker tests
remain outstanding.

### What the podcast research changed

**R2-D2: perform a line with an intention.** In the published transcript of
Twenty Thousand Hertz's *Pew Pew!*, Burtt describes vocalizing with the ARP keyboard
until he could identify what a phrase was communicating. The same episode's
Burtt excerpts describe grouping Chewbacca material by emotional inflection.
Our application: give each Poppy expression an intended response before choosing
its sound parameters. The shared timbre should not force every response into the
same rhythm. [Episode and transcript, R2-D2 section near the end](https://www.20k.org/episodes/starwarspewpew).

**BB-8: meaning and timing precede the electronic treatment.** On *Bullseye*,
Ben Schwartz describes recording and improvising dialogue that helped editors
understand BB-8's responses; several electronic approaches were tried. This is
firsthand evidence about the performance process, not a complete final DSP recipe.
Our application: curious gets a hesitant lead-in and a longer question; ready gets
one brief acknowledgement; wrong gets a falling correction rather than the happy
contour played lower. [Transcript, 17:25–21:54; especially 20:11](https://maximumfun.org/transcripts/bullseye-with-jesse-thorn/transcript-bullseye-with-jesse-thorn-ben-schwartz-on-playing-sonic-the-hedgehog-jean-ralphio-and-more/).

Matthew Wood separately describes using placeholder dialogue as an editorial
guide, and the need for BB-8 and R2-D2 to sound distinct when conversing. Our
application is a recognizably Poppy palette with different phrase structures,
not an imitation of a movie droid. [Wood and Acord interview](https://bigshinyrobot.com/star-wars/interview-star-wars-force-awakens-sound-editing-team/).

**Roz: leave the performance audible.** In *Radio Atlantic*, Randy Thom explains
that heavy processing gave way to more of Nyong'o's performance; subtle body
resonance still suggested a machine. Our application: preserve expressive contour
and dynamic contrast instead of adding effects to every layer.
[Episode and transcript](https://www.theatlantic.com/podcasts/archive/2025/02/wild-robot-sound-design/681856/).

Thom's Skywalker Sound interview describes exploring pneumatic/hydraulic movement
sounds and performed breath for Roz, instead of default servo noises. Our
application is to shape the noise with the action and envelope, at a quiet level.
Poppy's touch transients remain a separate material from its expressive voice.
[Skywalker Sound interview](https://www.skysound.com/news/skywalker-sounds-randy-thom-brings-his-love-of-sonic-storytelling-to-the-wild-robot/).

**WALL-E: a new sound still needs a familiar expressive basis.** Burtt describes
balancing human and machine qualities and tailoring sound timing to animation.
Our application: yawn and shaken are the approved reference vocabulary; the new
voices develop different actions from it. Playback should eventually be timed
with Poppy's motion. [Burtt's masterclass](https://editorial.rottentomatoes.com/article/exclusive-ben-burtts-walle-sound-masterclass/).

Further listening: [Tonebenders 299, The Wild Robot](https://tonebenderspodcast.com/299-the-wild-robot/)
and [Dolby 49, Conversations With Film Sound Legends](https://www.dolby.com/creator-lab/podcast/film-sound-legends/).
Their episode descriptions were inspected; the implementation claims above rely
on the available transcripts and creator interviews, not an assumed listening.
Exa podcast search was unavailable in this session, so discovery used web search.
No film recordings were measured or embedded. Emotional recognizability still
requires listening; mathematical checks cannot establish that by themselves.

## Touch: click and thump

`Cue::TouchDown` is the thump/contact sound; `Cue::TouchClick` is the click.
[src/cues.rs](src/cues.rs) uses smooth amplitude packets, integrated pitch sweeps,
a weak second resonator and a little noise. It contains no voice score or recorded PCM. The 250/58 ms containers match the references.
Touch-down retains the reference's leading material: its main impact is around
30 ms into the file. Click swells into an impact around 4 ms. This timing is
intentional reference matching; application latency should be evaluated separately.

Fixed source-level calibration factors (0.97592 for down, 1.08391 for click)
match **each cue's original RMS/total energy**. They are not adjusted on every
render and do not normalize user pitch/gain changes. Matching RMS does not prove
identical perceived loudness, and it does not make the two cues equally loud to
each other. A final listening check on Poppy's speaker remains necessary.

```rust
use r2d2_audio::{Cue, CueConfig, CueEngine};
let mut click = CueEngine::new(Cue::TouchClick, CueConfig::default()).unwrap();
let mut pcm = [0i16; 512];
let count = click.fill(&mut pcm); // repeat until finished; consume pcm[..count]
```

## Evidence and comparison

The [reference analysis](docs/reference-analysis.md) records the measured
fundamentals, time-varying repetition rates, harmonic changes and impact envelopes.
Its original findings are preserved separately from the implementation follow-up.
Yawn and shaken keep their previously measured reference fit. Awake and ready
are now intentionally redesigned utterances, with new duration and contour; their
reference comparisons are reported without claiming the previous fit. The
click's improvement is principally its onset/sweep/envelope, not its average pitch,
which was already reasonably close in the previous version.

```sh
cargo run --release -- demo
uv run tools/analyze_audio.py --out output/analysis-after
uv run tools/verify_audio.py
```

The pinned analysis scripts produce spectrograms, confidence-gated pitch tracks,
pulse-rate measurements, JSON and CSVs. `verify_audio.py` checks source hashes,
reference targets, the five protected favourites, yawn presence and a matrix of **180**
character renders (12 expressions × 3 intensities × 5 seeds). These are selected
acoustic and software checks, not a perceptual-equivalence score.

Session artifacts under gitignored `output/`:

- `before-reference-fit/`: previous synth WAVs, source snapshots and analysis.
- `accepted-core/`: default core WAVs before the yawn clarity change.
  Shaken remains byte-identical; awake and ready were subsequently redesigned.
  The user's exact audition settings were not captured, so these are explicitly default-setting baselines.
- `before-minimal-engine/`: pre-refactor WAVs and sources for all expressions;
  this records the earlier renderer refactor, before the later expression redesign.
- `kernel-check/preservation.json`: all 14 sounds preserved by the renderer-only refactor.
- `before-expression-redesign/`: the immediate prior takes, source and analysis;
  yawn and shaken were preserved at that stage.
- `before-organic/`: the more evenly articulated musical versions, retained for comparison.
- `before-performer/`: the immediate pre-rebuild sources and all five approved voices across five seeds.
- `performer-trials/`: 63 comparison takes, optional level-matched copies, 21 spectrograms and source manifests.
- `analysis-after/`: current comparisons against the six firmware originals.
- `verification.json`: acoustic checks, presence comparison and rendered-take hashes.
- `showcase/`: 36 takes, a character scene and reproduction manifest.
- `range/`: 18 free takes, 12 before/after pairs, settings and source hashes.
  [Measured spectrum grid](output/range/spectrum.png) and [measurements](output/range/analysis.json)
  show the resulting harmonic motion. Run `uv run tools/analyze_range.py` after
  `python3 tools/voice_range.py` to regenerate them. Rapid glides reduce periodic
  pitch confidence, and strong upper harmonics can cause octave errors. Coverage
  is reported rather than silently filled in; these tracks are estimates.

## Firmware fit and storage

Read-only inspection of `../device`, HEAD `70d8058`, found Rust edition 2024,
`esp-hal ~1.2.2`, `esp-rtos 0.4.0` and target `xtensa-esp32s3-none-elf`.
The `no_std` library cross-builds for that target. No firmware files were changed
and no hardware was flashed.

The integration seam is the **source generator** inside the existing playback
owner: replace zlib inflation into 512-sample blocks with `Engine::fill` or
`CueEngine::fill`. Preserve admission, service polling, abort/error handling,
queue/backpressure, drain/finish and sample-rate restoration. There is no installed
firmware adapter in this prototype.

Follow `../device/firmware/docs/audio-path.md`:

- 44.1 kHz Philips 16-bit mono for effects; existing 35% SFX/user gain once.
  At 48 kHz, current firmware selects speech DSP, which is not the SFX path.
- MAX98357A: BCLK GPIO9, LRCLK GPIO10, DIN GPIO8, SD_MODE GPIO3.
- Clocks on → SD high → 8 ms tON wait → writes; stop with SD low → clocks off.
- Firmware owns interruption and queue clearing. Natural endings are faded;
  dropping an engine is not itself a hardware mute or cancellation fade.
- The small Ole Wolff speaker has little useful output below about 600 Hz.
  Low fundamentals with audible upper harmonics need a real speaker check.

The six recordings total **976,198 raw bytes**. Previously verified matching
miniz-zlib build assets total **753,513 bytes**: 737,778 voice and 15,735 touch.
Procedural generation replaces that bank with DSP code, control scores and the
4100-byte sine table. New variations need a seed/parameters, not more recordings.
These figures are asset costs, **not net linked firmware savings**; actual flash
savings require an integrated before/after firmware build. Desktop WAV exports
still use disk space. Generation trades storage for CPU work.

On this host `Engine` is 1952 bytes (previously 2224), `Phrase` 1864 bytes (previously 2120), plus the caller's
1024-byte buffer. Target layout and construction stack temporaries may differ.
No global state, heap, locks or I/O occur during rendering. `fill` writes the same
samples regardless of buffer size, returns the valid count and zeroes unused output.
Empty phrases finish immediately; an empty buffer makes no progress. Custom
phrases have at most 16 validated gestures. Floating-point bit identity across
architectures is not promised.

## Verification and remaining hardware work

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo +esp build --lib --release --target xtensa-esp32s3-none-elf -Z build-std=core --offline
cargo run --release -- bench
python3 tests/studio_http.py       # studio must be running
node --check web/studio.js
```

Tests cover streaming invariance, endpoints, bounds, invalid parameters, identity
and seeded performance, continuous score joins, impact timing, WAV/API parity,
ZIP exports, comparisons and the listening set. The free-composer tests sweep
5,000 input/seed combinations, plus rendered boundary cases at both rates.
The 18-take acoustic range check confirms bounded output and multiple spectral
peaks; this does not prove subjective richness or emotional recognition. Host timing is reported by `bench`
and saved for this session in `output/benchmark.txt`; it is **not ESP32 timing**.

Hardware acceptance still requires measuring worst-case render time with Wi-Fi
and capture active, underruns, interrupted playback, actual speaker timbre and
loudness. A 512-sample block spans 11.61 ms at 44.1 kHz, but firmware notes warn
that initial DMA headroom can be only about 6 ms. The deliverable here is the
validated desktop/embedded-compatible prototype and the evidence needed for that
next integration experiment.
