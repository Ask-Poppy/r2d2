# Reference audio: pitch, pulse timing and texture

Historical baseline analysis, 29 October 2026. Six firmware PCM references compared with the pre-revision default
seed-1 procedural WAVs from this session. This is a signal analysis, not a claim
of perceptual equivalence or physical speaker acceptance. No synthesis settings
were changed during this analysis pass.

## Implementation follow-up

The original analysis below describes the **pre-revision** synth, preserved in
`output/before-reference-fit/`. It is not a description of the new renderer.
The current engine uses continuous control curves, changing harmonic weights,
asymmetric breath pulses and separately shaped touch packets. All twelve
expressions use the same articulated renderer. The latest preserve set is yawn,
awake, shaken, sad and bored. The seven rebuilt voices and free inputs use the
action vocabulary documented at the end of this file.

Earlier on 30 October, the first expression redesign preserved **yawn and shaken** and both
touch cues. Awake and ready were intentionally redesigned with the other eight
expressions, so their old reference-fit metrics are historical, not acceptance
targets for the new utterances. The current six comparisons are in
`output/analysis-after/`; the immediately preceding analysis is archived in
`output/before-expression-redesign/analysis/`. The [current range audit](../output/range/analysis.json)
and [spectrum grid](../output/range/spectrum.png) assess the shared composer.
The README records the creator interviews and podcast transcripts that informed
the new phrasing; the numerical controls are our design choices.

The following table records the **pre-redesign reference-fit pass**:

| Voice | Reference median energy centroid | Previous synth | Pre-redesign synth |
| --- | ---: | ---: | ---: |
| Awake | 997 Hz | 1376 Hz | 973 Hz |
| Yawn | 424 Hz | 798 Hz | 431 Hz |
| Shaken | 894 Hz | 1791 Hz | 811 Hz |
| Ready | 897 Hz | 2090 Hz | 954 Hz |

Frequency balance is only one dimension. The preserved yawn pulse rates in the four
measured windows are 9.21, 14.82, 16.56 and 15.77 Hz, against 9.26, 14.69, 16.39
and 15.59 Hz in the reference. Its broad pitch rise and two amplitude swells are
preserved. Extra fifth/seventh partials address the reported muffled opening:
over the first 0.8 s, Hann-windowed spectral energy in 600–2000 Hz increases from
0.22% to 1.76% of total energy, without changing duration or pitch controls.
This measures added upper content, not perceived clarity on the physical speaker.

Touch-down peaks around 30.6 ms, versus 29.9 ms in the reference. Click peaks
around 4.1 ms, versus 3.8 ms. The click's average spectral centroid was already
close in the old model (1311 versus 1299 Hz); the revised value is about 1365 Hz.
Its meaningful improvement is the swelling packet and changing within-packet
frequency, not a better whole-file average. Fixed cue calibration matches each
original's RMS/energy to within 0.1 dB at default settings. This does not assert
equal perceived loudness between the two different cues.

Shaken remains byte-identical to the default core snapshot taken
before the requested yawn clarity change. Awake and ready are now different
utterances following the later redesign request. Exact settings of the user's listening
session were not captured. There are still differences from the recordings:
the earlier reference-fit ready and current shaken were quieter overall, transient microstructure is simplified,
and fine harmonic/inharmonic details are not reconstructed. The system is an
expressive procedural interpretation, not sample-identical resynthesis.

Current evidence:

- [Current measured values](../output/analysis-after/measurements.json)
- [Acoustic verification and 180-take matrix](../output/verification.json)
- [Awake](../output/analysis-after/startup_awake.png), [yawn](../output/analysis-after/startup_yawn.png), [shaken](../output/analysis-after/startup_shaken.png), [ready](../output/analysis-after/ready.png)
- [Yawn pulse timing](../output/analysis-after/yawn-timing.png), [thump](../output/analysis-after/touch_down.png), [click](../output/analysis-after/touch_click.png)

Regenerate with `cargo run --release -- demo`, then
`uv run tools/analyze_audio.py --out output/analysis-after`, then
`uv run tools/verify_audio.py`. Source hashes are checked before claims are used.

## Original findings: what changed the synthesis direction

The largest mismatch is the **behavior of the sound over time**. Several
references have rising or falling tonal bands, strongly uneven amplitude,
transient excitation, changing repetition rates and lingering components.
The current renderer tends to make discrete, almost constant-level notes with
regular modulation and clean starts/stops.

The references do not consistently contain more upper-frequency energy or more
simultaneous strong spectral peaks. Some are much darker and spectrally simpler
than our current version. Their perceived richness cannot be reduced to a single
spectral-width number. Adding general FM, noise and upper harmonics was not a
source-backed solution to all of them.

## Findings by sound

| Reference | Measured behavior | Procedural mismatch |
| --- | --- | --- |
| **Yawn** | Rising periodic pitch, roughly 150 Hz early to 560 Hz later; strong repeated amplitude bursts whose spacing changes. | Four sustained notes, much higher pitch and relatively regular sinusoidal modulation. |
| **Awake** | Continuous curved pitch gestures and irregular amplitude; strong tonal band often around 700–1400 Hz, with a long quiet tail. | Shorter, separated notes with flatter loudness, more persistent upper partials and a different melodic contour. |
| **Shaken** | A build into sharp repeated bursts around 0.25–0.9 s, a pause, then a separate falling sound around 1.5 s. | Starts at full note level, remains much brighter, and omits that long pause and late return. |
| **Ready** | Strong bands settle around 660, 740 and 990 Hz. Their relative harmonic strength changes and prior components linger. | Three clean, separated notes climbing much higher, ending around the 2 kHz region. |
| **Touch-down** | Main impact arrives after low-level leading material, peaks around 30 ms into the file and sweeps downward. | Starts immediately and fades smoothly; its initial excitation and envelope shape differ. |
| **Touch-click** | Main energy swells into a narrow packet near 4 ms, followed by a rapid fall and a quieter textured tail. | An immediate, nearly stationary ring with a bright front spike. Similar average pitch does not make it the same click. |

### Yawn: the key correction

The pitch estimate on confident frames gives these representative windows:

| Reference time | Median periodic pitch |
| --- | ---: |
| 0.12–0.25 s | 154 Hz |
| 0.50–0.80 s | 192 Hz |
| 1.30–1.60 s | 442 Hz |
| 2.10–2.70 s | 564 Hz |

The envelope repeatedly collapses toward silence and is excited again. With a
5 ms RMS envelope, 12 ms smoothing and 40 ms minimum peak separation:

| Reference time | Median local pulse rate | Sensitivity at 10–20% peak prominence |
| --- | ---: | ---: |
| 0.49–1.10 s | 9.3 pulses/s | 8.7–9.3 |
| 1.20–1.80 s | 14.7 pulses/s | 14.7 |
| 1.90–2.30 s | 16.4 pulses/s | 16.4–16.6 |
| 2.30–2.70 s | 15.6 pulses/s | 15.6 |

These are **local repetition rates, not musical BPM**, and they do not imply a
single continuous acceleration law. The sound has distinct phases. A regular
7.5 Hz pitch wobble over four note envelopes does not reproduce that behavior.
The current 400 Hz carrier floor also prevents a direct match to its early
fundamental. Keeping a lower fundamental while shaping audible harmonics for the
speaker is a more suitable experiment than transposing every component upward.

At 0.15 s, a 46 ms spectral slice has components near **151, 307, 452, 600 and
748 Hz**. The 452 Hz component is only about 3 dB below the strongest one. At
1.4 s, the same analysis finds a dominant component near 447 Hz and a much
weaker one near 904 Hz. The harmonic balance changes substantially through the
reference. Those are representative windows, not a stationary harmonic recipe.

See [pitch and pulse timing](../output/before-reference-fit/analysis/yawn-timing.png) and the
[full reference/procedural comparison](../output/before-reference-fit/analysis/startup_yawn.png).

### Ready and awake: extra brightness is not the missing ingredient

For ready, representative spectral slices show:

- 0.15 s: strongest band near 659 Hz, with a 328 Hz component about 8 dB lower.
- 0.35 s: bands near 740 and 1488 Hz; the upper band is only about 2.4 dB lower.
- 0.65 s: strongest band near 988 Hz, with quieter components near 738 and 1483 Hz.

This supports changing and overlapping components, rather than the same timbre
transposed for every note. It does not establish which original synthesizer,
recording or effect produced them.

Awake is comparatively whistle-like in selected windows: the strong bands near
1316 Hz at 0.3 s and 703 Hz at 0.9 s have little additional energy within 20 dB.
Its distinction is strongly in continuous pitch and amplitude phrasing. More
upper harmonics everywhere would move those portions further from the source.

The median active-frame **energy centroid** is approximately 897 Hz for ready
versus 2090 Hz for the current synth, and 997 versus 1376 Hz for awake. For shaken
it is 894 versus 1791 Hz. Centroid measures spectral energy balance, not perceived
quality or pitch; the comparison is descriptive and depends on the stated
activity threshold. These values argue against another blanket brightness boost.

### Touch sounds: excitation and envelope first

| Measure | Reference click | Current click |
| --- | ---: | ---: |
| RMS-envelope peak time | 3.83 ms | 0.29 ms |
| Interval containing 5–95% of energy | 2.34–4.97 ms | 0.07–3.22 ms |
| Dominant spectral ridge, active-frame median | 1335 Hz | 1292 Hz |
| Source-equivalent peak | 0.338 | 0.306 |

The reference's instantaneous phase within its main band is not a perfectly
constant-frequency ring. It has a broader, asymmetric spectral peak and faint
later structure. Moving the main energy to the correct time and reproducing its
rise/fall is the first correction; adding a high-frequency spike alone is not.

Touch-down peaks at **29.91 ms**, versus **0.39 ms** for the procedural sound.
Its reference contains 90% of its energy between **26.3 and 43.6 ms**. A
band-limited analytic-phase check estimates approximately **723 Hz** in
25–30 ms, **498 Hz** in 30–35 ms, **368 Hz** in 35–40 ms and **288 Hz** in
40–50 ms. Those are amplitude-gated local estimates, not exact note frequencies.

The low-level material before that impact must be distinguished from its actual
rise time. Align perceptual onsets when fitting the transient; preserving every
millisecond of leading material is a separate device-latency choice.

## Implications for the next model

1. **Fit timing and envelopes before adding texture.** Use measured pitch and
   amplitude trajectories as the baseline, then permit bounded variation.
2. **Give yawn and shaken a variable-rate pulse generator.** Pulse depth,
   repetition rate and pulse shape need independent control from vibrato.
3. **Allow changing harmonic weights and lingering layers.** A fixed harmonic
   blend on every note cannot reproduce the observed evolution.
4. **Use an onset-shaped, slightly changing-frequency packet for click.** Keep
   quieter resonance/noise tails separate from the main impact.
5. **Preserve deliberate phrasing when varying melodies.** Variation should
   perturb an expression's structure rather than replace its identifying rhythm.

These are implementation hypotheses supported by the measurements. Only a new
render and listening comparison can establish whether they improve the sound.

## Reproduce and inspect the historical baseline

```sh
uv run tools/analyze_audio.py --generated output/before-reference-fit --out output/before-reference-fit/analysis
```

The script declares pinned analysis-only dependencies. They are not firmware or
Rust runtime dependencies. It reads original signed little-endian mono PCM at
44.1 kHz. Generated WAVs are divided by the known 0.35 preview scalar so amplitude
plots compare source-equivalent signals. No loudness normalization is applied
except in the explicitly labeled normalized-envelope panel of the yawn timing
figure.

- [Measurements and SHA-256 source hashes](../output/before-reference-fit/analysis/measurements.json)
- [Machine-readable method settings](../output/before-reference-fit/analysis/method.json)
- [Awake comparison](../output/before-reference-fit/analysis/startup_awake.png)
- [Yawn comparison](../output/before-reference-fit/analysis/startup_yawn.png)
- [Shaken comparison](../output/before-reference-fit/analysis/startup_shaken.png)
- [Ready comparison](../output/before-reference-fit/analysis/ready.png)
- [Touch-down comparison](../output/before-reference-fit/analysis/touch_down.png)
- [Click comparison](../output/before-reference-fit/analysis/touch_click.png)

The output folder also contains per-frame spectral CSVs, confidence-gated pitch
CSVs and the run log. The figures use common reference/procedural axes and a
common −70 to −10 dBFS spectrogram scale. Touch figures zoom the onset; their
bottom spectrum uses the full file. They show the current default seed only,
not every possible procedural variation.

## Method and limits

- Voice spectrogram: Hann window, 1024 samples (23.2 ms), about 5 ms hop.
  Touch spectrogram: 128 samples (2.9 ms), about 0.5 ms hop. Both use a 4096-point
  FFT. Zero padding interpolates the frequency grid; it does not increase true
  frequency resolution. Very low touch frequencies are poorly resolved by the
  short spectrogram window and are cross-checked using analytic phase.
- Periodic-pitch estimate: a YIN-style difference/CMND estimator, 46 ms windows,
  about 5 ms hop, 75–2500 Hz search, 0.15 CMND threshold. Frames below the activity
  gate are omitted. This is a small implementation of the core estimator, not
  the full reference YIN implementation with all refinement stages.
- The estimator passes known 220, 880 and 1500 Hz tone checks and an 8 Hz
  frequency-modulated tone check. That validates basic operation, not all
  inharmonic or rapidly changing audio. See the original
  [YIN paper](https://pubmed.ncbi.nlm.nih.gov/12002874/) and its
  [implementation notes](https://labrosa.ee.columbia.edu/doc/yin.html).
- Periodicity is not identical to perceived pitch. Harmonic ambiguity, octave
  selection and simultaneous components are visible in parts of ready and the
  current synthetic voices. The current shaken preset has confident periodic
  pitch on only about 8% of active frames; a single pitch curve is not an honest
  description of it. No YIN pitch estimate is used for the tiny touch impacts.
- The independent short-transient check uses a zero-phase 80–2500 Hz bandpass,
  Hilbert phase derivative and approximately 1 ms smoothing, gated at 10% of
  analytic-envelope peak. Multiple components and low-amplitude regions can
  distort this estimate, so it corroborates direction rather than exact notes.
- Spectral statistics use frames above max(0.001, 10% of peak RMS envelope).
  Frequency-component counts are window-dependent and are not counts of physical
  sound sources. A broad whole-file spectrum alone cannot distinguish pitch
  motion from simultaneous richness.
- Peak-derived pulse rates depend on smoothing and thresholds; the yawn finding
  was checked across three prominence thresholds. They are not a beat tracker,
  word detector, or count of semantic syllables.
- Stored duration is not audible duration. For example, ready is a 2.76 s file
  but its 5–95% energy interval is about 0.014–0.603 s. Whole-file RMS and crest
  factor are affected by such tails; they are not used as proof of richness.
- This is a deterministic engineering comparison of six files, not a statistical
  listening study. It cannot identify the original production technique, prove
  subjective similarity, or establish how the device speaker reproduces the bass.

## Follow-up: why the new voices can still feel lifeless (2026-10-30)

The user prefers yawn and shaken and reports that the redesigned musical voices
still lack life. This is a diagnosis of the current implementation, not a claim
that the problem has been solved. No synthesis code, presets or audio files were
changed during this investigation. Exa and its podcast-search tool were absent
from the session's available tools; research used web search and primary sources.

### Evidence from the actual composer

Run `uv run tools/diagnose_voice.py`. It calls the Rust `inspect_voice` example,
exports the actual control values, and produces
[pre-rebuild control plots](../output/before-performer/voice-diagnosis/controls.png) and
[pre-rebuild measurements with source hashes](../output/before-performer/voice-diagnosis/analysis.json).
The plot was visually inspected. Three seeds (1, 42, 1901) are included; the plot
and table below use seed 1. These are default composer controls, before vibrato,
pulse multiplication, output gain and speaker response—not estimated audio pitch.
“Active” means amplitude control > 0.1, not a perceptual audibility threshold.

| Voice | Active pitch control range | Pulse depth | Structural observation |
| --- | --- | --- | --- |
| Yawn | 141–565 Hz | 0.98 throughout | One long unfolding contour, several unequal swells, a sustained change to a clearer tone. |
| Shaken | 184–1000 Hz | 0.88 → 0.25 | Fluttering rise, near-silence, then a short clear high squeak and collapse. |
| Alarm | 509–745 Hz | 0.82 throughout | Three similar amplitude/tone cycles around high–low–high pitch anchors. |
| Celebrate | 438–1069 Hz | 0.88 throughout | Four similar tone-opening cycles under an ascending arpeggio. |

The generator repeats a three-segment rise/catch/return unit. Slurs improved
connections but did not change this underlying repetition. Harmonic colour also
travels through the same ordered palette in each unit. The new BRIGHT palette
strongly emphasizes harmonics two and four; the approved scores do not use that
palette. Yawn spends much of its active time in ROUND. Its median first-harmonic
weight share is 0.78 versus alarm's 0.18 (first four weight controls only, not
measured acoustic energy). Shaken's median is 0.36 and celebration's 0.48:
there is no simple “more fundamental = better” rule. Shaken's transition between
kinds of sound is the more useful clue.

The renderer already makes both favourites. That is strong practical evidence
for fixing composition and articulation before replacing the synthesis kernel.
Likely weaknesses, in priority order:

1. **Repeated articulation.** Pitch varies more than the identity of each vocal
   gesture. The result can resemble notes through a shared effect.
2. **Too little phrase-level contrast.** Alarm and celebration have no interval
   of lightly pulsed voicing. Shaken deliberately changes that behaviour. Yawn
   retains deep pulsing but compensates with a different large-scale development;
   variable pulse depth is therefore an option, not a universal recipe.
3. **Restricted performance shape.** Alarm's active pitch span is narrow relative
   to both favourites. The melody has become the principal structure. More
   octave range by itself would not establish a better performance.
4. **Independent small variations without a shared action.** Timing/pitch jitter
   moves a note around without necessarily communicating a catch, effort, release
   or change of mind. More random variation is not an acceptance criterion.

### Guidance from primary sources

**Performance comes first.** Lucasfilm's description of its vintage Ben Burtt
interview explains that early R2-D2 tests lacked human quality, and that infant-like
vocal performance combined with electronics supplied expressive inflection.
This supports preserving gesture and intention before polishing timbre; it does
not require storing recordings in Poppy. [Official Star Wars interview](https://www.youtube.com/watch?v=eUwnFYBPMlU).
The published description was read; this investigation did not listen to the video.

**Control breath, pitch and articulation separately.** Perry Cook's NIME paper
identifies those control dimensions in expressive singing instruments. It also
provides separate unvoiced breath and continuous pitch control. Our application
is three internal trajectories with their own timing, coordinated by an intended
vocal action. They should neither be locked to one envelope nor randomized
independently at every point. [Cook, 2005](https://nime.org/proceedings/2005/nime2005_236.pdf).

**Added complexity does not guarantee appeal.** A study with 237 participants
and 588 artificial calls found relationships between pitch, call duration and
emotion ratings. Pulse-train categories were generally judged more intense and
negative; few stimuli were strongly positive. It measured valence/intensity,
not Poppy-like personality or “aliveness.” This argues for testing clear versus
rough passages rather than treating added harmonics as an automatic improvement.
[Scientific Reports, 2020](https://www.nature.com/articles/s41598-020-63504-8).

**Musical prosody can retain a specific identity.** Savery, Zahray and Weinberg
collected improvised nonverbal musical phrases from one vocalist and evaluated
emotional interpretations with listeners. Their choice preserved a particular
performer's style, with an explicit limitation on generality. For Poppy, the two
approved sounds should remain the style examples; generic musical rules alone
are insufficient. [Emotional Musical Prosody, 2020](https://arxiv.org/pdf/2010.04839).

**A more vocal source is a separate experiment.** STK's VoicForm combines voiced
excitation, noise, periodic/random vibrato, and four moving resonances, with
independent voiced/unvoiced and spectral-tilt controls. Our current harmonic
weights move with fundamental frequency; they are not an independently moving
vocal tract. A small resonance model might expand the palette, but its necessity
is unproven when the existing renderer already produces the favourites.
[Official ChucK/STK documentation, VoicForm](https://chuck.stanford.edu/doc/reference/ugens-stk.html).

**Irregularity has different timescales.** NCVS distinguishes cycle-scale jitter
and amplitude shimmer from deliberate vibrato. Adding a periodic wobble is not
the same as modelling natural perturbations. Nor does the source support the
claim that more instability always sounds better. If tested, small correlated
fluctuations should be a separate, bounded layer.
[NCVS voice tutorial](https://ncvs.org/tutorials/fluctuations-and-perturbations-of-the-voice/).

**A practical R2 project offers useful sequencing ideas, with caveats.** The
R2-D2 Vocalizer author describes organizing different sound families and applying
family-specific sequencing and variation. That is useful inspiration for a
small procedural vocabulary. The project itself relies on original recordings;
its assertions about synthesis being impossible or the robot being sentient are
not conclusions supported by this investigation. Its recipe and code were not
adopted. [Creator's process account](https://humancyborgrelations.com/r2d2/).

### The next controlled revision

Keep yawn and shaken byte-identical. Keep the simple public inputs. Replace the
single repeated vocal unit internally with a few actions using the existing
renderer: rounded murmur, pressured flutter, clear whistle, catch and release.
These are mathematical control shapes, not PCM clips. Select the action and its
role before selecting note targets. Musical patterns remain recognizable peak
relationships within the performance, rather than dictating every articulation.

A candidate celebration could start with a low gathering sound, tumble through
two quick rising chirps, open into a brief clear whistle and relax. An alarm can
keep high–low–high while the first call builds pressure and the last becomes a
shorter, clearer insistence. These are proposed directions, not validated takes.

Test changes separately:

1. Freeze current melody, duration and output gain. Compare current articulation
   with a version that moves from the approved flutter/round palette into a clear
   lightly pulsed ending. This tests the palette/phonation hypothesis.
2. Hold the winning palette fixed. Compare repeated-note construction with
   unequal, role-specific vocal actions. This tests phrase structure.
3. Only then compare a tiny independent resonance/noise model against the existing
   renderer. Keep it only if listeners prefer it and it preserves Poppy's identity.

Internally, pressure P(t), pitch target T(t) and articulation M(t) can each be
short control curves. Map pressure to envelope and some spectral tilt; let M(t)
choose harmonic balance and pulse depth; let pitch approach T(t) with a
role-specific attack, overshoot or release. The curves should overlap without
all peaking simultaneously. Optional slow bounded drift can use
`d[k+1] = rho*d[k] + (1-rho)*r[k]`, with `0 < rho < 1` and bounded seeded `r`.
This is a proposed control strategy, not a fitted physiological model or a new
renderer requirement. Compile curves to the existing fixed-capacity gestures.

For auditioning, randomize A/B order, keep gain fixed and provide an additional
loudness-matched comparison so a level difference cannot silently decide the
result. Judge “sounds like the same Poppy,” “feels alive,” intended expression,
and annoyance separately. A few repeated listens and multiple seeds matter more
than another harmonic-count threshold. Existing bounds, deterministic streaming,
anchor hashes and target build checks remain engineering gates; none establishes
subjective success. The next revision needs listening acceptance before it is
propagated across all expressions.


## Implemented performer rebuild (2026-10-30)

The user expanded the preserve set to **yawn, awake, shaken, sad and bored**.
All seven remaining expressions—ready, curious, happy, alarm, celebrate, wrong,
waiting—now use the action vocabulary in `src/performer.rs`. The three-input
custom generator uses that same compiler. The five favourites keep their prior
composition behaviour, checked against five seeds each. Both touch cues remain
unchanged.

The rebuild changes phrase structure as well as tone: a gathering sound can
continue into a flutter, release, and return as a clear chirp or whistle. Deep
pulsing no longer accompanies every note. Musical peak relationships remain for
alarm and celebration. The compiler preserves connected pitch/amplitude/harmonic
endpoints and switches pulse depth only at zero pressure. It uses the existing
fixed-capacity phrase and renderer without adding sampled audio or public knobs.

The [controlled comparison](../output/performer-trials/index.html), served at
<http://127.0.0.1:8765/trials>, includes previous, tone-only and rebuilt versions
for seven voices and three seeds (63 takes plus matched-level copies). The tone
trial is tested to leave all controls except harmonic weights unchanged. The
[common-scale spectrograms](../output/performer-trials/comparison.png) were visually
inspected: the tone-only version retains the former contours, while the rebuild
has different phrase structure and clearer final voicing. This supports selection
against the design requirements; it does not establish a listener preference.

The final request for more highs adds higher brief chirp/whistle peaks and extra
fifth/seventh-partial presence in those clear actions, with bounded levels.
The full rebuild is selected in the live studio. Active RMS matching in the
comparison is optional and attenuates to each comparison group's quietest active
RMS; it does not alter the engine's actual gain. Human judgement of character and
real-speaker playback are still required. The measured source/control checks are
recorded in `output/verification.json` and `output/completion-audit.json`.

## Audio brand direction and first listening decisions (30 October)

The product reference is [Poppy's character sheet](../../spark/spec/poppy-character-sheet.md),
especially “Range, without a routine” and “Sound as part of the action,” read
alongside the company context's accepted calm-technology foundation. The intended
identity is warm, curious and playful, with enough specificity to feel like the
same character across different actions. These are design intentions; the
listening decisions below are the actual evidence for sound preference.

The five approved anchors provide different kinds of development. Yawn sustains
a long pitch rise through a pressure catch and second swell. Awake has a long
staggered opening and shorter reply. Shaken changes from hollow pulsing to a
brief high clear response. Sad falls, with a weaker second breath. Bored is one
low utterance that catches and returns. Their identity is not one pitch, one
melody, or permanent brightness. The control inspector now measures all twelve
voices across three seeds and plots all five anchors together. Those curves are
composer controls, not estimated perceived loudness or scores of organicness.

The refinement uses the same renderer and simple input API. A shared gathering
action now catches and swells again while pitch continues moving; a single
bounded timing tendency carries across the phrase, rather than only independent
note jitter. `w(u)=u+a*u*(1-u)`, with `|a|<=0.18`, changes internal timing while
preserving endpoints and total duration. Explicit relative stress gives each
part a role. Happy and alarm start directly with a flutter; celebration builds
toward its final whistle. Requested high accents remain. No changes to the five
approved composers or either touch cue were needed.

| Product moment | Intended distinction | Use / restraint |
| --- | --- | --- |
| Ready | Brief, dependable acknowledgement | Confirm actual readiness once; make repeated use comfortable. |
| Curious | Hesitation followed by upward openness | An invitation, with room for an answer. |
| Happy | Quick, playful response with lighter follow-through | Enjoy a shared moment; less ceremonial than celebration. |
| Alarm | Prompt high–low call, then clear high reply | A requested timer or actionable event; repetition belongs to the application. |
| Celebrate | Growing pressure and upward musical resolution | A larger shared achievement; avoid constant reward punctuation. |
| Wrong | Brief reaction that softens and falls | An action failed; do not imply judgment of the person. |
| Waiting | Small ongoing-effort cue, then space | Only when there is useful activity to convey; silence remains an option. |
| Bored / sad / yawn / shaken | Theatrical character range, already liked | Never a demand for attention or a claim that the person must meet Poppy's needs. |
| Touch | Immediate contact and click | Separate physical feedback; keep existing calibration. |

The listening room at `/listen` hides version labels, shuffles A/B assignment per
moment, and offers three seeds. Single expressions can use approximate active-RMS
level matching; authored scenes retain real engine levels and silence. Eight
ready takes form a repetition stress test, not a proposed timer policy. Preferences,
notes, starts/completions, reveal history, settings and source/audio hashes export
to JSON. This is a practical individual review, not a double-blind population study.

Simon completed eight comparisons in audition `234302f9ca5983963014`. Both takes
were played to completion in every rated pair; ratings preceded version reveals.
Seven ratings used seed 1, with one additional ready comparison at seed 42. All
used approximate level matching; playback device was not specified.

| Expression | Recorded choice | Implementation decision |
| --- | --- | --- |
| Ready, seed 1 | Previous | Restore the prior performer, including its seeded arithmetic. |
| Ready, seed 42 | Both work | Consistent with retaining the previous family. |
| Curious | Both work | Retain the refined candidate; no claim it won. |
| Happy | Both work | Retain the refined candidate; no claim it won. |
| Alarm | Candidate | Retain the quicker, accented performance. |
| Celebrate | Candidate | Retain the growing emphasis and clearer final flourish. |
| Wrong | Candidate | Retain the softer falling reply. |
| Waiting | Neither | Rework; neither version is accepted. |

The original export is in `output/listening-reviews/`, with the full reviewed
source and every compared WAV archived under its audition ID. The five favourites
remain exact across five checked seeds. A winning take guides the family; it does
not establish that every seed, energy level or physical speaker rendition is
accepted. Scenes and repetition did not receive ratings in this review.

The next listening pass should target unresolved waiting, then compare the
selected set in context and on the device. Keep recognisable timing and direction
for functional signals; permit more phrasing variation in playful reactions.
Judge identity, intent, texture, fatigue and comfortable level separately. Bounds,
reproducibility and target builds remain engineering gates, not substitutes for
those judgments.

### Research-led waiting revision

The follow-up request was to diagnose and improve the sound autonomously, rather
than ask the listener to supply the design. Three additional primary sources
informed the experiment:

- Burtt's account describes transforming an expressive performance through
  real-time stretching and repitching while retaining useful electronic texture.
  The transferable idea here is to preserve the relationship among controls in
  an effective performance. We do not reproduce his recorded-voice workflow or
  claim that this synthesizer models WALL-E's voice.
  [Symbolic Sound's interview transcript](https://news.symbolicsound.com/2024/09/thinking-through-sound-ben-burtt-and-the-voice-of-wall-e/).
- Brewster, Wright and Edwards organize auditory families through timbre,
  register and rhythm, and caution that loudness alone is a poor way to make
  meanings distinct. Applied here: preserve Poppy's timbral family, change the
  phrase's behavior, and compare at controlled levels.
  [Glasgow earcon guidelines](https://www.dcs.gla.ac.uk/~stephen/earcon_guidelines.shtml).
- Sanoubari et al. describe quiet, lengthened, relatively level, creaky
  backchannels used to encourage continuation. Their exploratory study involved
  ten people directing a robot through a human operator; it did not validate
  synthetic waiting sounds. It motivates a restrained ongoing-effort hypothesis,
  not a universal rule for robot emotion.
  [HRI 2024 workshop paper, §5.3](https://arxiv.org/pdf/2403.08144).

`tools/analyze_waiting.py` measures actual PCM from all five approved anchors,
both rejected waiting versions, the initial gather-only replacement, and three
controlled alternatives. `examples/waiting_study.rs` renders the alternatives
with the real engine. The study separates full-gesture transfer from an isolated
upper-partial change, at three seeds. It retains both original-level and
active-RMS-matched WAVs. The reviewed source/audio remains immutable.

| Seed-1 take | Active fraction¹ | Longest internal inactive interval¹ | 800–2500 Hz energy fraction² |
| --- | ---: | ---: | ---: |
| Rejected earlier waiting | 29% | 0.92 s | 0.9% |
| Rejected refined waiting | 29% | 0.91 s | 0.7% |
| Gather-only replacement | 57% | 0.07 s | 0.9% |
| Compact bored trajectory | 56% | 0.04 s | 1.7% |
| Compact bored with presence | 56% | 0.04 s | 3.0% |
| Compact shaken body | 49% | 0.03 s | 1.7% |

¹ RMS envelope above 10% of its own maximum; intervals bridge sub-25 ms gaps.
This describes relative signal activity, not audibility in a room. ² Hann-windowed
whole-utterance periodogram. The band and threshold are descriptive choices, not
perceptual quality targets. Pitch/register and duration influence these values.

The rejected pattern spends most of its duration between two disconnected
events. The gather-only replacement fixes that gap, but loses some of bored's
moving harmonic structure: it reaches a largely clear final body, while bored's
changing overtone balance persists through its catch and renewed swell. The
compact shaken option retains a faster rising/descending flutter and fades much
earlier in the phrase. These observations motivated selecting **compact bored
with presence** for waiting: one continuous, quieter gesture with the approved
internal development and a restrained increase in upper detail. This is a design
selection supported by analysis, not a new recorded listener preference.

The transform is small: normalize the control score to 1050 ms, multiply its pitch
landmarks by 1.35 and source level by 0.62, then multiply the fifth/seventh-partial
presence by 1.6, capped at 0.15. Preserve all relative timing, pitch/pressure
relationships, harmonic trajectories and seeded warble. The three-segment score
is synthesized afresh; no audio file is embedded. Bored itself remains untouched.

The [waiting study](http://127.0.0.1:8765/waiting) contains all three alternatives,
approved references, rejected versions and the common-scale plot. Reproduce it
with `uv run tools/analyze_waiting.py`. Its `analysis.json` records measurements,
method limits and hashes. The live studio uses the selected waiting candidate;
ready and the other selected performers stay pinned by `tools/verify_brand.py`.
