# r2d2-audio — Poppy's `#![no_std]` Procedural Voice & Micro-Cue Engine

Lean, allocation-free, zero-dependency procedural voice and homework guidance cue engine for **Poppy** on ESP32-S3, paired with a zero-dependency local Sound Studio for performing, sculpting, and authoring cues.

## Architecture

Everything Poppy vocalizes—from a 155 ms two-syllable nod (`step-done`) to a full conversational phrase—runs through **one physical vocal tract** (`WARM / HOLLOW / BRIGHT / CLEAR` harmonics with small-speaker compensation and asymmetric breath packets) driven by smooth cubic landmark curves:

- **`Engine` (`524 B` SRAM):** Block-rendered (`CTRL_BLOCK = 16`) streaming vocal synthesizer using a `u32` phase-accumulated quarter-wave LUT (`sin_u32`, `1,028 B` in flash, zero runtime `libm`/trig).
- **`PatchEngine` (`56 B` SRAM) & `TutorCue`:** Compact polyphonic vocal micro-cues (`step-done`, `hint-nudge`, `try-again`, `idea-chime`, `solved`, `focus-bell`) stored as up to 6 landmarks (`ms hz pressure openness @gain`) in [poppy.cues](poppy.cues) with real silent pauses and coherent phrase-level seeded variation (`register`, `span`, `rubato`).
- **`CueEngine` (`~64 B` SRAM):** Hardware tactile transients (`touch-click`, `touch-down`, `loading-tick`, `confirm`, `reset-warn`).
- **`Creature` (`744 B` SRAM):** Self-aware firmware voice + 2-slot polyphonic cue mixer (`soft_clip`), rapid-poke restraint, anti-repetition, evening `Focus` mode (`set_focus`), and sample-accurate `SyncEvent` markers (`HapticKind` & `VisualKind`)—calm technology with zero streaks or reward spam.

All streaming renderers produce **bit-identical PCM across any DMA buffer size** (`1..=2048` samples) with guaranteed silent endpoints.

## Performance & Footprint

Measured with `cargo run --release -- bench`:

- **Voice core (`Engine`):** `~3,446×` realtime on host (`p99 = 9.8 µs` per 512-sample block vs `11,610 µs` deadline)
- **Vocal micro-cues (`PatchEngine`, 2,000 renders):** `~1,120×` realtime
- **SRAM:** `Engine` `524 B` · `PatchEngine` `56 B` · `Creature` `744 B` · `SINE` LUT `1,028 B` (ROM)
- **ESP32-S3 target:** `cargo +esp build --lib --release --target xtensa-esp32s3-none-elf -Z build-std=core --offline`

## Local Sound Studio

Run the interactive local studio (uses the real Rust renderer; Bun + vanilla JS/SVG with zero npm dependencies):

```sh
bun tools/studio.ts
# Open http://127.0.0.1:8765
```

- **Soundboard (`/`):** Hardware keycap sampler (`1–8`, `Q–Y`, `A–L`, `Space`), live cursor-tracking and Web Audio `AnalyserNode`-reactive Poppy OLED stage, polyphonic voice + cue layering, and a 2D `Energy × Pace` expression pad.
- **Cue Lab (`/cues`):** Sculpt the 6 guidance micro-cues on an interactive 2-lane `Melody (Hz)` + `Voice Pressure & Openness` curve canvas (drag landmarks, double-click to insert, `● Hum a cue` mic capture via `r2d2 capture`, 2D `Warmth × Liveliness` shaper) and save straight to [poppy.cues](poppy.cues).
- **Direct & Record (`/hum`):** Hum a full phrase for any firmware event, audition live variations, and save directly to [poppy.character](poppy.character).

## CLI & Testing

```sh
cargo test                                         # Full Rust test suite (34 tests)
cargo clippy --all-targets -- -D warnings          # Lint check
cargo run --release -- bench                       # Throughput & struct byte sizes
bun tests/studio_http.ts                           # Smoke-test running studio on :8765
bun tools/sync_firmware.ts --check                 # Check drift vs ../device/firmware
```

## Syncing Into Firmware

This crate is the single source of truth for `../device/firmware/rust/vendor/r2d2-audio`:

```sh
bun tools/sync_firmware.ts
```

Copies `src/*.rs`, `build.rs`, `poppy.character`, and `poppy.cues` into the firmware vendor crate. Note that shipping firmware currently triggers `Sound::Confirm` on USB plug-in and `Sound::TouchDown` on unplug (`firmware/src/feedback.rs`), while `Act::Charge` remains available as an optional vocal plug-in perk.
