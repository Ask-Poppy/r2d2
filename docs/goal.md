# Goal: a generative Poppy voice engine

**Today's handmade sounds are good. Build an engine that generates new Poppy sounds
of the same quality from intent (energy, mood, question or statement, length), so
nobody has to hand-make each score. It is built from the gestures of the handmade
favourites, not from geometric shapes typed in code.**

## Done means all of these are true

1. **A blind mix passes.** Simon hears generated takes mixed with the handmade
   favourites and cannot reliably tell which are which: at most chance plus a margin,
   over at least 20 trials.
2. **Intent controls it.** Changing energy, mood, question or statement, and length
   gives audibly different, fitting sounds, and every call produces a fresh take that
   is never a repeat.
3. **It is still the device engine.** `no_std`, no allocation and no recordings. The
   firmware generator stays within 2,304 B and the firmware's own build passes.

## Source material

The five handmade favourites: yawn and shaken (`src/scores.rs`), and awake, sad and
bored (`src/voice.rs`). Their exact curves stay locked by `tests/locked.rs`; the
generator reuses their gestures and never replaces them.

## Learned so far (2026-11-12)

- Small modulation changes (drift, swoops) and spectral tweaks (bite, register) were
  either inaudible to Simon or made things worse. All of them were removed.
- Spectrogram pictures misled me twice: a linear axis hid large changes, and a log
  colour scale made faint content look strong. Check heard pitch, level and band
  energy in numbers before bringing anything to Simon.
- Driving the engine with a real performance's curves sounds alive, and
  `Engine::reset_curve` plays curves at full detail. Simon's verdict, though: the
  handmade sounds are already good, and what's missing is *generation*.
- The performer rebuild (`src/performer.rs`, geometric actions) is the part Simon
  called lifeless.

## How I work

- Bring Simon only takes I have checked in numbers and pictures, and say what to
  listen for.
- One step at a time: decompose the favourites, then generate from intent, then the
  blind mix.
- No new pages or tools unless a decision depends on them.

## Criterion 1 revised by Simon (2026-11-12): pitch motion only

The bite and texture metrics measured near-silence: the recordings have essentially
no energy above 4 kHz, and chasing the bite metric added hiss. Criterion 1 is now
pitch motion only: `uv run tools/check_motion.py` renders every expression (3 seeds)
and the generated intents, and fails any whose pitch sits flat more often than the
band (≤ 15%; the recordings measure 0–2%). Sounds without 200 ms of continuous pitch
can't be measured this way and are listed as such. Simon's ears judge everything else.

**Update, same day:** Simon dropped criterion 1 entirely. The favourites (awake 30–39%
flat, yawn 20–25%) are approved handmade sounds, and arcs small enough to keep their
character were inaudible. `tools/check_motion.py` stays as a diagnostic only. What
remains: the blind A/B with Simon's verdict (criterion 2), and the device limits plus
the firmware's own build (criterion 3).

## Result (2026-11-12)

- **Criterion 2:** in the blind deck (`output/alive-audition`, served at `/listen`) Simon
  heard no difference, so no expression got worse. Asked whether the current sounds,
  including the generated takes, sound alive and like Poppy rather than a film droid:
  "Alive, and Poppy".
- **Criterion 3:** the firmware's own `make -C rust check image` passes with this
  library synced into a scratch copy of `../device`. That covers the procedural sound
  tests, the 2,304 B generator assertion, and a 1.2 MB image at 29% of the partition.
  The library is `no_std`, with no allocation and no recordings.
- **Not done:** `../device` itself has not been changed; syncing it is
  `python3 tools/sync_firmware.py` followed by the firmware's HIL and speaker
  acceptance. Nothing has been played on the device.

## Film-droid references (Simon's `~/Downloads/robot-sfx`, reference only, measured only)

- 32 clips (R2-D2, BB-8, WALL-E, EVE) were converted to WAV in scratch and measured.
  None was copied into the repo or the product.
- **No band.** The droids span bite 3.9–70 dB, texture 0.00–0.42 and pitch flatness
  0–100%. These metrics don't capture "alive", which supports dropping criterion 1.
- **Distinctness.** On 5 features (heard pitch, pitch range, >4 kHz share, centroid,
  voiced share), each droid's nearest other droid is at a median distance of 0.91. Each
  Poppy sound (12 expressions at seed 2, plus generated takes) is 1.31–3.83 from its
  nearest droid; the closest are curious (1.31) and yawn (1.50). R2-D2 carries 3–8% of
  its energy above 4 kHz, while Poppy carries about 0–0.1%. This supports Simon's ear
  verdict ("Poppy", not a film droid); it does not replace it.
