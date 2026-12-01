//! Unified streaming knot-curve synthesizer and tactile transient cues.
use crate::{
    Error, Intent, Key, MAX_KNOTS, Mood, Random, SAMPLE_RATE, in_range, sin, sin_u32, smooth, wrap,
};

const CTRL_BLOCK: usize = 16;
const TURN_SCALE: f32 = 4_294_967_296.0;

/// One landmark along a continuous vocal trajectory (20 bytes).
/// Two consecutive knots with `pressure == 0` form a silent pause.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub ms: f32,
    pub hz: f32,
    /// 0..1 vocal pressure / amplitude.
    pub pressure: f32,
    /// 0 = warm odd harmonics, 0.35 = hollow, 0.60 = bright, 1 = clear whistle.
    pub openness: f32,
    /// Breath-packet pulse rate in Hz (0..40).
    pub pulse_hz: f32,
}

impl Knot {
    pub const ZERO: Self = Self {
        ms: 0.,
        hz: 300.,
        pressure: 0.,
        openness: 0.,
        pulse_hz: 0.,
    };

    pub const fn new(ms: f32, hz: f32, pressure: f32, openness: f32, pulse_hz: f32) -> Self {
        Self {
            ms,
            hz,
            pressure,
            openness,
            pulse_hz,
        }
    }

    fn valid(self) -> bool {
        in_range(self.ms, 0., 60_000.)
            && in_range(self.hz, 75., 3000.)
            && in_range(self.pressure, 0., 1.)
            && in_range(self.openness, 0., 1.)
            && in_range(self.pulse_hz, 0., 40.)
    }
}

/// Fixed-size vocal phrase score (~428 bytes). Zero heap allocation.
#[derive(Clone, Copy)]
pub struct Contour {
    pub(crate) knots: [Knot; MAX_KNOTS],
    pub(crate) len: u8,
    pub level: f32,
    pub vibrato_hz: f32,
    pub vibrato_depth: f32,
    pub breath: f32,
    pub pulse_depth: f32,
    /// 0 = rounded pulse, 1 = quick inhale with longer release.
    pub pulse_skew: f32,
}

impl Default for Contour {
    fn default() -> Self {
        Self::new()
    }
}

impl Contour {
    pub const fn new() -> Self {
        Self {
            knots: [Knot::ZERO; MAX_KNOTS],
            len: 0,
            level: 1.0,
            vibrato_hz: 6.0,
            vibrato_depth: 0.02,
            breath: 0.012,
            pulse_depth: 0.85,
            pulse_skew: 0.60,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(&mut self, knot: Knot) -> Result<(), Error> {
        if !knot.valid() {
            return Err(Error::InvalidParameter);
        }
        let len = self.len as usize;
        if len > 0 && knot.ms < self.knots[len - 1].ms {
            return Err(Error::InvalidParameter);
        }
        if len == MAX_KNOTS {
            return Err(Error::PhraseFull);
        }
        self.knots[len] = knot;
        self.len += 1;
        Ok(())
    }

    pub fn knots(&self) -> &[Knot] {
        &self.knots[..self.len as usize]
    }

    pub fn duration_ms(&self) -> f32 {
        if self.len < 2 {
            0.
        } else {
            self.knots[self.len as usize - 1].ms - self.knots[0].ms
        }
    }

    pub fn for_mood(mood: Mood, seed: u32) -> Self {
        let mut c = Self::new();
        crate::compose::mood_into(mood, seed, &mut c);
        c
    }

    pub fn for_intent(intent: Intent, seed: u32) -> Result<Self, Error> {
        let mut c = Self::new();
        crate::compose::intent_into(intent, seed, &mut c)?;
        Ok(c)
    }

    pub fn from_keys(keys: &[Key]) -> Result<Self, Error> {
        let mut c = Self::new();
        crate::compose::keys_into(keys.iter().copied(), &mut c)?;
        Ok(c)
    }

    fn valid(&self) -> bool {
        self.len >= 2
            && in_range(self.level, 0., 1.)
            && in_range(self.vibrato_hz, 0., 30.)
            && in_range(self.vibrato_depth, 0., 0.15)
            && in_range(self.breath, 0., 0.15)
            && in_range(self.pulse_depth, 0., 1.)
            && in_range(self.pulse_skew, 0., 1.)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub sample_rate: u32,
    /// Multiplicative pitch control, 0.5..2.0.
    pub pitch: f32,
    /// 0.5..2.0; larger means faster, including pauses.
    pub speed: f32,
    /// 0..1; scales upper harmonics and breath around the reference colour (0.7).
    pub character: f32,
    /// 0..2; scales pitch warble, with 1 retaining nominal character.
    pub warble: f32,
    /// Source-level amplitude, 0..1. Firmware applies its SFX scalar once.
    pub gain: f32,
    pub seed: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sample_rate: SAMPLE_RATE,
            pitch: 1.0,
            speed: 1.0,
            character: 0.7,
            warble: 1.0,
            gain: 1.0,
            seed: 1,
        }
    }
}

/// Single-owner streaming Poppy vocal synthesizer (~524 bytes total).
/// `fill` produces bit-identical samples regardless of DMA buffer size.
pub struct Engine {
    contour: Contour,
    pitch: f32,
    speed: f32,
    character: f32,
    warble: f32,
    gain: f32,
    rng: Random,
    seg: u8,
    ctrl_rem: u8,
    flags: u8,
    pos: u32,
    seg_frames: u32,
    carrier: u32,
    carrier_inc: u32,
    vibrato: f32,
    tremolo: f32,
    prev_noise: f32,
    noise_high: f32,
    env: f32,
    d_env: f32,
    tex_gain: f32,
    harmonics: [f32; 6],
}

const FLAG_SILENT: u8 = 1;
const FLAG_ONSET: u8 = 2;
const FLAG_OFFSET: u8 = 4;
const FLAG_RATE_48K: u8 = 8;

impl Engine {
    pub const fn empty() -> Self {
        Self {
            contour: Contour::new(),
            pitch: 1.,
            speed: 1.,
            character: 0.7,
            warble: 1.,
            gain: 1.,
            rng: Random(1),
            seg: 0,
            ctrl_rem: 0,
            flags: FLAG_SILENT | FLAG_RATE_48K,
            pos: 0,
            seg_frames: 0,
            carrier: 0,
            carrier_inc: 0,
            vibrato: 0.,
            tremolo: 0.,
            prev_noise: 0.,
            noise_high: 0.,
            env: 0.,
            d_env: 0.,
            tex_gain: 0.,
            harmonics: [0.; 6],
        }
    }

    pub fn new(contour: Contour, config: Config) -> Result<Self, Error> {
        let mut engine = Self::empty();
        engine.contour = contour;
        engine.restart(config)?;
        Ok(engine)
    }

    pub fn reset_mood(&mut self, mood: Mood, config: Config) -> Result<(), Error> {
        crate::compose::mood_into(mood, config.seed, &mut self.contour);
        self.restart(config)
    }

    pub fn reset_intent(&mut self, intent: Intent, config: Config) -> Result<(), Error> {
        crate::compose::intent_into(intent, config.seed, &mut self.contour)?;
        self.restart(config)
    }

    pub(crate) fn reset_intent_avoid(
        &mut self,
        intent: Intent,
        config: Config,
        avoid: Option<u8>,
    ) -> Result<u8, Error> {
        let variant =
            crate::compose::intent_into_avoid(intent, config.seed, avoid, &mut self.contour)?;
        self.restart(config)?;
        Ok(variant)
    }

    pub fn reset_keys(
        &mut self,
        keys: impl IntoIterator<Item = Key>,
        config: Config,
    ) -> Result<(), Error> {
        crate::compose::keys_into_varied(keys, config.seed, &mut self.contour)?;
        self.restart(config)
    }

    pub fn stop(&mut self) {
        self.seg = self.contour.len.saturating_sub(1);
        self.pos = 0;
        self.seg_frames = 0;
        self.ctrl_rem = 0;
    }

    pub fn is_finished(&self) -> bool {
        self.contour.len < 2 || (self.seg as usize) + 1 >= self.contour.len as usize
    }

    pub fn total_samples(&self) -> usize {
        if self.contour.len < 2 {
            return 0;
        }
        let mut total = 0usize;
        for i in 0..self.contour.len as usize - 1 {
            let dt = self.contour.knots[i + 1].ms - self.contour.knots[i].ms;
            total += self.frames(dt) as usize;
        }
        total
    }

    fn restart(&mut self, config: Config) -> Result<(), Error> {
        if !self.contour.valid()
            || !matches!(config.sample_rate, 44_100 | 48_000)
            || !in_range(config.pitch, 0.5, 2.0)
            || !in_range(config.speed, 0.5, 2.0)
            || !in_range(config.character, 0.0, 1.0)
            || !in_range(config.warble, 0.0, 2.0)
            || !in_range(config.gain, 0.0, 1.0)
        {
            return Err(Error::InvalidParameter);
        }
        self.pitch = config.pitch;
        self.speed = config.speed;
        self.character = config.character;
        self.warble = config.warble;
        self.gain = config.gain;
        self.flags = if config.sample_rate == 48_000 {
            FLAG_RATE_48K
        } else {
            0
        };
        self.rng = Random::new(config.seed);
        self.seg = 0;
        self.ctrl_rem = 0;
        self.reset_oscillators();
        self.begin_segment();
        Ok(())
    }

    fn reset_oscillators(&mut self) {
        self.carrier = 0;
        self.carrier_inc = 0;
        self.vibrato = 0.;
        self.tremolo = 0.;
        self.prev_noise = 0.;
        self.noise_high = 0.;
        self.env = 0.;
        self.d_env = 0.;
    }

    #[inline]
    fn sample_rate(&self) -> u32 {
        if (self.flags & FLAG_RATE_48K) != 0 {
            48_000
        } else {
            44_100
        }
    }

    fn frames(&self, ms: f32) -> u32 {
        (ms * self.sample_rate() as f32 / (1000.0 * self.speed) + 0.5) as u32
    }

    fn is_seg_silent(&self, i: usize) -> bool {
        let a = self.contour.knots[i];
        let b = self.contour.knots[i + 1];
        a.pressure <= 1e-4 && b.pressure <= 1e-4
    }

    fn begin_segment(&mut self) {
        let rate_flag = self.flags & FLAG_RATE_48K;
        while !self.is_finished() {
            let idx = self.seg as usize;
            let a = self.contour.knots[idx];
            let b = self.contour.knots[idx + 1];
            let frames = self.frames(b.ms - a.ms);
            if frames == 0 {
                self.seg += 1;
                continue;
            }
            self.pos = 0;
            self.seg_frames = frames;
            self.ctrl_rem = 0;
            let silent = self.is_seg_silent(idx);
            let onset = !silent && (idx == 0 || self.is_seg_silent(idx - 1));
            let offset =
                !silent && (idx + 2 >= self.contour.len as usize || self.is_seg_silent(idx + 1));
            self.flags = rate_flag
                | (if silent { FLAG_SILENT } else { 0 })
                | (if onset { FLAG_ONSET } else { 0 })
                | (if offset { FLAG_OFFSET } else { 0 });
            if onset {
                self.reset_oscillators();
            }
            return;
        }
    }

    #[inline]
    fn env_at(&self, p: u32, s: f32, tremolo_phase: f32) -> f32 {
        let (inv_atk, inv_rel) = if (self.flags & FLAG_RATE_48K) != 0 {
            (1.0 / (0.004 * 48_000.0), 1.0 / (0.008 * 48_000.0))
        } else {
            (1.0 / (0.004 * 44_100.0), 1.0 / (0.008 * 44_100.0))
        };
        let idx = self.seg as usize;
        let a = self.contour.knots[idx];
        let b = self.contour.knots[idx + 1];
        let pressure = a.pressure + (b.pressure - a.pressure) * s;
        let pulse_hz = a.pulse_hz + (b.pulse_hz - a.pulse_hz) * s;

        let pv = 0.5 + 0.5 * sin(tremolo_phase);
        let rounded = pv * pv;
        let asymmetric = if tremolo_phase < 0.16 {
            smooth(tremolo_phase * (1.0 / 0.16))
        } else {
            let rel = (1.0 - tremolo_phase) * (1.0 / 0.84);
            rel * rel
        };
        let packet = rounded + self.contour.pulse_skew * (asymmetric - rounded);
        let eff_depth = self.contour.pulse_depth * (pulse_hz * 0.25).clamp(0., 1.);
        let pulse = 1.0 - eff_depth + eff_depth * packet;

        let attack = if (self.flags & FLAG_ONSET) != 0 {
            smooth((p as f32 * inv_atk).min(1.))
        } else {
            1.
        };
        let release = if (self.flags & FLAG_OFFSET) != 0 {
            smooth(((self.seg_frames - 1 - p) as f32 * inv_rel).min(1.))
        } else {
            1.
        };
        0.7 * pressure * pulse * attack * release * self.contour.level * self.gain
    }

    fn step_control(&mut self, blk: usize) {
        let idx = self.seg as usize;
        let a = self.contour.knots[idx];
        let b = self.contour.knots[idx + 1];
        let (fs, phase_scale) = if (self.flags & FLAG_RATE_48K) != 0 {
            (48_000.0f32, TURN_SCALE / 48_000.0)
        } else {
            (44_100.0f32, TURN_SCALE / 44_100.0)
        };
        let inv_seg = if self.seg_frames > 1 {
            1.0 / (self.seg_frames - 1) as f32
        } else {
            0.0
        };

        let u0 = if self.seg_frames > 1 {
            (self.pos as f32 * inv_seg).min(1.0)
        } else {
            1.0
        };
        let s0 = smooth(u0);

        let u_mid = if self.seg_frames > 1 {
            ((self.pos as f32 + 0.5 * blk as f32) * inv_seg).min(1.0)
        } else {
            1.0
        };
        let s_mid = smooth(u_mid);

        let base_hz = (a.hz + (b.hz - a.hz) * s_mid) * self.pitch;
        let depth = (self.contour.vibrato_depth * self.warble).min(0.15);
        let vib_mid = wrap(self.vibrato + 0.5 * blk as f32 * self.contour.vibrato_hz / fs);
        let hz = (base_hz * (1.0 + depth * sin(vib_mid))).clamp(37.5, 5200.0);
        self.carrier_inc = (hz * phase_scale + 0.5) as u32;

        let openness = (a.openness + (b.openness - a.openness) * s_mid).clamp(0., 1.);
        let pulse_hz = a.pulse_hz + (b.pulse_hz - a.pulse_hz) * s_mid;

        let colour = self.character * (1.0 / 0.7);
        let mut h4 = openness_harmonics(openness);
        let mut presence = (0.13 - 0.00016 * hz).clamp(0.035, 0.12);
        tune_for_speaker(&mut h4, &mut presence, hz);

        let pres = presence * colour;
        let raw = [
            h4[0],
            h4[1] * colour,
            h4[2] * colour,
            h4[3] * colour,
            0.7 * pres,
            0.3 * pres,
        ];
        let sum = (raw[0] + raw[1] + raw[2] + raw[3] + pres).max(1.0);
        let inv_sum = 1.0 / sum;
        let inv_band = 1.0 / (0.08 * fs);
        let nyq_top = 0.48 * fs;
        const PARTIALS: [f32; 6] = [1., 2., 3., 4., 5., 9.];
        for k in 0..6 {
            let band = ((nyq_top - PARTIALS[k] * hz) * inv_band).clamp(0., 1.);
            self.harmonics[k] = raw[k] * inv_sum * band;
        }

        let e0 = self.env_at(self.pos, s0, self.tremolo);
        let blk_f = blk as f32;
        let next_trem = wrap(self.tremolo + blk_f * pulse_hz * self.speed / fs);
        self.vibrato = wrap(self.vibrato + blk_f * self.contour.vibrato_hz / fs);

        let end_pos = self.pos + blk as u32;
        if end_pos < self.seg_frames {
            let s1 = smooth((end_pos as f32 * inv_seg).min(1.0));
            let e1 = self.env_at(end_pos, s1, next_trem);
            self.env = e0;
            self.d_env = (e1 - e0) / blk_f;
        } else if blk > 1 {
            let last_p = self.seg_frames - 1;
            let e_last = self.env_at(last_p, 1.0, next_trem);
            self.env = e0;
            self.d_env = (e_last - e0) / (blk - 1) as f32;
        } else {
            self.env = e0;
            self.d_env = 0.0;
        }
        self.tremolo = next_trem;
        self.tex_gain = 0.25 * self.contour.breath * self.character;
        self.ctrl_rem = blk as u8;
    }

    /// Number of valid samples written; unused tail is zeroed.
    pub fn fill(&mut self, output: &mut [i16]) -> usize {
        let len = output.len();
        let mut out_idx = 0;
        while out_idx < len && !self.is_finished() {
            let seg_rem = (self.seg_frames - self.pos) as usize;
            if (self.flags & FLAG_SILENT) != 0 {
                let n = seg_rem.min(len - out_idx);
                output[out_idx..out_idx + n].fill(0);
                out_idx += n;
                self.pos += n as u32;
                if self.pos >= self.seg_frames {
                    self.seg += 1;
                    self.begin_segment();
                }
                continue;
            }

            if self.ctrl_rem == 0 {
                let blk = seg_rem.min(CTRL_BLOCK);
                self.step_control(blk);
            }

            let run = (self.ctrl_rem as usize).min(len - out_idx);
            let h = self.harmonics;
            let inc = self.carrier_inc;
            let tex_scale = self.tex_gain;
            let d_env = self.d_env;
            let mut carrier = self.carrier;
            let mut env = self.env;
            let mut prev_noise = self.prev_noise;
            let mut noise_high = self.noise_high;

            for slot in &mut output[out_idx..out_idx + run] {
                let mut voice = h[0] * sin_u32(carrier)
                    + h[1] * sin_u32(carrier.wrapping_shl(1))
                    + h[2] * sin_u32(carrier.wrapping_mul(3))
                    + h[3] * sin_u32(carrier.wrapping_shl(2));
                if h[4] > 0.0 {
                    voice += h[4] * sin_u32(carrier.wrapping_mul(5))
                        + h[5] * sin_u32(carrier.wrapping_mul(9));
                }

                let breath = self.rng.signed();
                noise_high = 0.85 * (noise_high + breath - prev_noise);
                prev_noise = breath;
                let value = (voice + tex_scale * noise_high) * env;
                *slot = (value.clamp(-0.98, 0.98) * 32767.0) as i16;

                carrier = carrier.wrapping_add(inc);
                env += d_env;
            }

            self.carrier = carrier;
            self.env = env;
            self.prev_noise = prev_noise;
            self.noise_high = noise_high;
            self.ctrl_rem -= run as u8;
            self.pos += run as u32;
            out_idx += run;

            if self.pos >= self.seg_frames {
                if (self.flags & FLAG_OFFSET) != 0 {
                    output[out_idx - 1] = 0;
                }
                if (self.flags & FLAG_ONSET) != 0 && self.pos == run as u32 {
                    output[out_idx - run] = 0;
                }
                self.seg += 1;
                self.begin_segment();
            }
        }
        output[out_idx..].fill(0);
        out_idx
    }
}

/// Poppy's four vocal colours along a single 0..1 openness axis.
pub(crate) fn openness_harmonics(openness: f32) -> [f32; 4] {
    const WARM: [f32; 4] = [0.50, 0.10, 0.35, 0.03];
    const HOLLOW: [f32; 4] = [0.21, 0.66, 0.09, 0.025];
    const BRIGHT: [f32; 4] = [0.09, 0.51, 0.035, 0.36];
    const CLEAR: [f32; 4] = [0.94, 0.025, 0.015, 0.005];
    let (a, b, t) = if openness < 0.35 {
        (WARM, HOLLOW, openness / 0.35)
    } else if openness < 0.60 {
        (HOLLOW, BRIGHT, (openness - 0.35) / 0.25)
    } else {
        (BRIGHT, CLEAR, (openness - 0.60) / 0.40)
    };
    core::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
}

/// Smoothly shift unusable sub-600 Hz bass into the strongest audible partial.
pub(crate) fn tune_for_speaker(weights: &mut [f32; 4], presence: &mut f32, hz: f32) {
    let mut best_k = None;
    let mut best_w = -1.0f32;
    for (k, &w) in weights.iter().enumerate() {
        let partial = hz * (k + 1) as f32;
        if (600.0..=3200.0).contains(&partial) && w > best_w {
            best_w = w;
            best_k = Some(k);
        }
    }
    if let Some(target) = best_k {
        let mut moved = 0.0;
        for (k, w) in weights.iter_mut().enumerate() {
            let partial = hz * (k + 1) as f32;
            if partial < 650.0 {
                let low = smooth(((650.0 - partial) / 200.0).clamp(0., 1.));
                let shift = *w * 0.78 * low;
                moved += shift;
                *w -= shift;
            }
        }
        weights[target] += moved;
    }
    let low_boost = smooth(((650.0 - hz) / 200.0).clamp(0., 1.));
    *presence = (*presence * 1.2).clamp(0.03 + 0.09 * low_boost, 0.15);
}

// ---------------------------------------------------------------------------
// Tactile touch cues (damped transients)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    TouchDown,
    TouchClick,
    /// Ultra-soft tactile tick paired with `Haptic::Loading` during processing.
    LoadingTick,
    /// Clean two-tap confirm for settings applied / pairing complete.
    Confirm,
    /// Low tactile double-pulse during factory-reset hold (`ResetWarning`).
    ResetWarn,
}

impl Cue {
    pub const ALL: [Self; 5] = [
        Self::TouchClick,
        Self::TouchDown,
        Self::LoadingTick,
        Self::Confirm,
        Self::ResetWarn,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TouchDown => "touch-down",
            Self::TouchClick => "touch-click",
            Self::LoadingTick => "loading-tick",
            Self::Confirm => "confirm",
            Self::ResetWarn => "reset-warn",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CueConfig {
    pub sample_rate: u32,
    pub pitch: f32,
    pub gain: f32,
    pub speed: f32,
    pub seed: u32,
}

impl Default for CueConfig {
    fn default() -> Self {
        Self {
            sample_rate: SAMPLE_RATE,
            pitch: 1.0,
            gain: 1.0,
            speed: 1.0,
            seed: 1,
        }
    }
}

#[derive(Clone, Copy)]
enum CueState {
    Transient {
        tail_phase: f32,
    },
    Tick {
        x1: f32,
        x2: f32,
        y1: f32,
        y2: f32,
        body_env: f32,
        air_env: f32,
    },
}

/// Source-level s16 mono tactile cue synthesizer (~60 bytes).
#[derive(Clone, Copy)]
pub struct CueEngine {
    cue: Cue,
    rate_48k: bool,
    pitch: f32,
    gain: f32,
    speed: f32,
    rng: Random,
    position: u32,
    total: u32,
    phase: f32,
    prev_noise: f32,
    state: CueState,
}

impl CueEngine {
    pub fn new(cue: Cue, config: CueConfig) -> Result<Self, Error> {
        if !matches!(config.sample_rate, 44_100 | 48_000)
            || !in_range(config.pitch, 0.5, 2.0)
            || !in_range(config.gain, 0.0, 1.0)
            || !in_range(config.speed, 0.5, 2.0)
        {
            return Err(Error::InvalidParameter);
        }
        let duration = match cue {
            Cue::TouchDown => 0.250,
            Cue::TouchClick => 0.058,
            Cue::LoadingTick => 0.014,
            Cue::Confirm => 0.145,
            Cue::ResetWarn => 0.190,
        };
        let fs = config.sample_rate as f32;
        let state = if cue == Cue::LoadingTick {
            CueState::Tick {
                x1: 0.,
                x2: 0.,
                y1: 0.,
                y2: 0.,
                body_env: 1.0,
                air_env: 1.0,
            }
        } else {
            CueState::Transient { tail_phase: 0. }
        };
        Ok(Self {
            cue,
            rate_48k: config.sample_rate == 48_000,
            pitch: config.pitch,
            gain: config.gain,
            speed: config.speed,
            rng: Random::new(config.seed),
            position: 0,
            total: (duration * fs / config.speed + 0.5) as u32,
            phase: 0.,
            prev_noise: 0.,
            state,
        })
    }

    pub fn total_samples(&self) -> usize {
        self.total as usize
    }

    pub fn remaining_samples(&self) -> usize {
        self.total.saturating_sub(self.position) as usize
    }

    pub fn is_finished(&self) -> bool {
        self.position >= self.total
    }

    #[inline]
    fn next_value(&mut self, fs: f32) -> f32 {
        let ms = 1000. * self.position as f32 / fs * self.speed;
        if let CueState::Tick {
            x1,
            x2,
            y1,
            y2,
            body_env,
            air_env,
        } = &mut self.state
        {
            let fc_turns = (1350.0 * self.pitch) / fs;
            let s = sin(fc_turns);
            let c = sin(fc_turns + 0.25);
            let alpha = s / (2.0 * 2.8);
            let a0 = 1.0 + alpha;
            let b0 = alpha / a0;
            let a1 = (-2.0 * c) / a0;
            let a2 = (1.0 - alpha) / a0;
            let step_ms = 1000.0 * self.speed / fs;
            let atk = if ms < 1.5 { smooth(ms / 1.5) } else { 1.0 };
            let end = smooth(((self.total - 1 - self.position) as f32 / (0.003 * fs)).min(1.));
            let x = self.rng.signed();
            let bp = b0 * (x - *x2) - a1 * *y1 - a2 * *y2;
            *x2 = *x1;
            *x1 = x;
            *y2 = *y1;
            *y1 = bp;
            let body = atk * *body_env * sin(self.phase);
            let air = 0.45 * atk * *air_env * bp;
            let hz = 420.0 + 100.0 * *body_env;
            let value = (0.13 * self.gain * end * (body + air)).clamp(-0.99, 0.99);
            self.phase = wrap(self.phase + hz * self.pitch / fs);
            if ms >= 0.75 {
                *body_env *= 1.0 - step_ms / 3.2;
            }
            *air_env *= 1.0 - step_ms / 2.2;
            self.position += 1;
            return value;
        }

        let (hz, env, tail, tail_hz) = match self.cue {
            Cue::TouchDown => (
                points(
                    &[
                        (0., 1100.),
                        (22., 960.),
                        (27., 723.),
                        (32.5, 498.),
                        (37.5, 368.),
                        (45., 288.),
                        (75., 180.),
                        (250., 110.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (18., 0.001),
                        (22., 0.018),
                        (26., 0.23),
                        (30., 0.65),
                        (35., 0.44),
                        (40., 0.25),
                        (50., 0.045),
                        (75., 0.002),
                        (250., 0.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (24., 0.006),
                        (32., 0.012),
                        (55., 0.003),
                        (250., 0.),
                    ],
                    ms,
                ),
                960.,
            ),
            Cue::TouchClick => (
                points(
                    &[
                        (0., 1560.),
                        (2.5, 1460.),
                        (3.5, 1460.),
                        (4.5, 1115.),
                        (6., 1280.),
                        (10., 1200.),
                        (58., 900.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (1., 0.009),
                        (2., 0.085),
                        (3., 0.26),
                        (3.8, 0.35),
                        (4.4, 0.31),
                        (5.1, 0.075),
                        (6.3, 0.035),
                        (8., 0.012),
                        (14., 0.002),
                        (58., 0.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (3., 0.018),
                        (5., 0.02),
                        (8., 0.01),
                        (16., 0.002),
                        (58., 0.),
                    ],
                    ms,
                ),
                810.,
            ),
            Cue::LoadingTick => (
                points(&[(0., 1850.), (3.0, 1550.), (7.0, 1350.), (14., 1200.)], ms),
                points(
                    &[
                        (0., 0.),
                        (1.0, 0.24),
                        (2.5, 0.14),
                        (5.0, 0.03),
                        (8.5, 0.004),
                        (14., 0.),
                    ],
                    ms,
                ),
                points(&[(0., 0.), (1.5, 0.025), (5.0, 0.002), (14., 0.)], ms),
                2400.,
            ),
            Cue::Confirm => (
                points(
                    &[
                        (0., 860.),
                        (35., 900.),
                        (55., 900.),
                        (66., 1310.),
                        (90., 1340.),
                        (145., 1280.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (4., 0.24),
                        (10., 0.30),
                        (24., 0.08),
                        (42., 0.004),
                        (62., 0.0),
                        (68., 0.30),
                        (76., 0.38),
                        (96., 0.16),
                        (124., 0.025),
                        (145., 0.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (10., 0.02),
                        (76., 0.035),
                        (120., 0.008),
                        (145., 0.),
                    ],
                    ms,
                ),
                1980.,
            ),
            Cue::ResetWarn => (
                points(
                    &[
                        (0., 360.),
                        (25., 310.),
                        (65., 265.),
                        (95., 290.),
                        (125., 250.),
                        (190., 210.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (6., 0.34),
                        (22., 0.42),
                        (55., 0.14),
                        (76., 0.01),
                        (92., 0.01),
                        (100., 0.36),
                        (118., 0.40),
                        (155., 0.14),
                        (180., 0.015),
                        (190., 0.),
                    ],
                    ms,
                ),
                points(
                    &[
                        (0., 0.),
                        (18., 0.03),
                        (110., 0.03),
                        (170., 0.005),
                        (190., 0.),
                    ],
                    ms,
                ),
                520.,
            ),
        };
        let random = self.rng.signed();
        let snap = 0.5 * (random - self.prev_noise);
        self.prev_noise = random;
        let ring = env
            * match self.cue {
                Cue::TouchClick | Cue::Confirm => {
                    0.96 * sin(self.phase)
                        + 0.068 * sin(2. * self.phase)
                        + 0.0224 * sin(3. * self.phase)
                }
                Cue::ResetWarn => 0.78 * sin(self.phase) + 0.22 * sin(2. * self.phase),
                Cue::TouchDown | Cue::LoadingTick => sin(self.phase),
            };
        let snap_gain = match self.cue {
            Cue::TouchClick => 0.048,
            Cue::TouchDown => 0.057,
            Cue::LoadingTick => 0.032,
            Cue::Confirm => 0.035,
            Cue::ResetWarn => 0.042,
        };
        let tail_phase = match &mut self.state {
            CueState::Transient { tail_phase } => tail_phase,
            CueState::Tick { .. } => unreachable!(),
        };
        let texture = tail * (0.9 * sin(*tail_phase) + 0.1 * snap) + env * snap_gain * snap;
        let ending = smooth(((self.total - 1 - self.position) as f32 / (0.002 * fs)).min(1.));
        let calibration = match self.cue {
            Cue::TouchDown => 0.97592,
            Cue::TouchClick => 1.08391,
            _ => 1.0,
        };
        let value = calibration * self.gain * ending * (ring + texture);
        self.phase = wrap(self.phase + hz * self.pitch / fs);
        *tail_phase = wrap(*tail_phase + tail_hz * self.pitch / fs);
        self.position += 1;
        value
    }

    pub fn fill(&mut self, output: &mut [i16]) -> usize {
        let mut count = 0;
        let fs = if self.rate_48k { 48_000.0 } else { 44_100.0 };
        for sample in output {
            *sample = 0;
            if self.is_finished() {
                continue;
            }
            let value = self.next_value(fs);
            *sample = (value * 32767.) as i16;
            count += 1;
        }
        count
    }

    pub(crate) fn mix_into(&mut self, output: &mut [i16]) -> usize {
        if self.is_finished() || output.is_empty() {
            return 0;
        }
        let fs = if self.rate_48k { 48_000.0 } else { 44_100.0 };
        let n = self.remaining_samples().min(output.len());
        for slot in &mut output[..n] {
            let value = self.next_value(fs);
            if *slot == 0 {
                *slot = (value * 32767.) as i16;
            } else {
                let existing = *slot as f32 * (1.0 / 32767.0);
                let limited = crate::patch::soft_clip(existing + value);
                *slot = (limited * 32767.) as i16;
            }
        }
        n
    }
}

fn points(knots: &[(f32, f32)], time: f32) -> f32 {
    for pair in knots.windows(2) {
        if time <= pair[1].0 {
            let u = ((time - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0., 1.);
            return pair[0].1 + smooth(u) * (pair[1].1 - pair[0].1);
        }
    }
    knots[knots.len() - 1].1
}
