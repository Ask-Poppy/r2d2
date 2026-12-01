#![no_std]
//! Lean, allocation-free procedural body voice for Poppy on ESP32-S3.
//!
//! No heap, OS, audio assets or runtime trig. Output is **source-level** signed
//! 16-bit mono PCM; apply the firmware SFX scalar (35% at max volume) once.

include!(concat!(env!("OUT_DIR"), "/sine.rs"));

pub const SAMPLE_RATE: u32 = 44_100;
pub const MAX_KNOTS: usize = 20;
/// Poppy's character file, embedded at build time; pass to `Creature::with_character`.
pub const CHARACTER: &str = include_str!("../poppy.character");
/// Poppy's open-source parametric cue bank, embedded at build time; pass to `lookup_cue_patch`.
pub const CUES: &str = include_str!("../poppy.cues");

mod compose;
mod creature;
pub mod patch;
mod synth;

pub use compose::{Act, Intent, Key, Mood};
pub use creature::{
    Creature, Event, HapticKind, Mind, Personality, Posture, SyncEvent, SyncKind, VisualKind,
};
pub use patch::{
    CueKnot, CuePatch, MAX_CUE_KNOTS, Macro, Modifier, PatchEngine, TutorCue, lookup_cue_patch,
    validate_cue_bank,
};
pub use synth::{Config, Contour, Cue, CueConfig, CueEngine, Engine, Knot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidParameter,
    PhraseFull,
}

pub(crate) fn in_range(v: f32, lo: f32, hi: f32) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

pub(crate) fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn wrap(mut phase: f32) -> f32 {
    phase -= phase as i32 as f32;
    if phase < 0.0 {
        phase += 1.0;
    }
    phase
}

/// Quarter-wave interpolated sine for phase in turns (0..1 = 0..2pi).
pub(crate) fn sin(phase: f32) -> f32 {
    let q = wrap(phase) * 4.0;
    let (u, sign) = if q < 1.0 {
        (q, 1.0)
    } else if q < 2.0 {
        (2.0 - q, 1.0)
    } else if q < 3.0 {
        (q - 2.0, -1.0)
    } else {
        (4.0 - q, -1.0)
    };
    let pos = u * 256.0;
    let i = (pos as usize).min(255);
    sign * (SINE[i] + (SINE[i + 1] - SINE[i]) * (pos - i as f32))
}

/// Branch-minimal quarter-wave interpolated sine for fixed-point phase (`0..=u32::MAX` = `0..2pi`).
#[inline(always)]
pub(crate) fn sin_u32(phase: u32) -> f32 {
    let in_quad = phase & 0x3fff_ffff;
    let u30 = if (phase & 0x4000_0000) != 0 {
        0x3fff_ffff - in_quad
    } else {
        in_quad
    };
    let i = (u30 >> 22) as usize;
    let frac = (u30 & 0x003f_ffff) as f32 * (1.0 / 4_194_304.0);
    let val = SINE[i] + (SINE[i + 1] - SINE[i]) * frac;
    if (phase & 0x8000_0000) != 0 {
        -val
    } else {
        val
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Random(pub(crate) u32);

impl Random {
    pub(crate) fn new(seed: u32) -> Self {
        let mut s = seed.wrapping_add(0x9e37_79b9);
        s = (s ^ (s >> 16)).wrapping_mul(0x85eb_ca6b);
        s = (s ^ (s >> 13)).wrapping_mul(0xc2b2_ae35);
        s ^= s >> 16;
        Self(if s == 0 { 0x6d2b_79f5 } else { s })
    }

    pub(crate) fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// Uniform in -1..1.
    pub(crate) fn signed(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (2.0 / 16_777_215.0) - 1.0
    }

    /// Uniform in 0..1.
    pub(crate) fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_215.0)
    }
}
