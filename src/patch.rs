//! Unified Poppy vocal micro-cues: every guidance cue is a compact landmark
//! trajectory (`CueKnot`: `ms, hz, pressure, openness`) driving Poppy's own vocal
//! tract (`WARM / HOLLOW / BRIGHT / CLEAR`) and breath packets, deformed coherently
//! per seed (`register`, melodic `span`, quadratic `rubato`).
use crate::{
    Contour, Error, Knot, Random, in_range, sin, sin_u32, smooth,
    synth::{openness_harmonics, tune_for_speaker},
};

pub const MAX_CUE_KNOTS: usize = 6;
const TURN_SCALE: f32 = 4_294_967_296.0;
const PFLAG_RATE_48K: u8 = 1;
const PFLAG_ANTICIPATE: u8 = 2;

/// One landmark along a Poppy vocal micro-cue (`16` bytes in authoring structs).
/// Two consecutive landmarks with `pressure == 0` form a real silent pause.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CueKnot {
    pub ms: f32,
    pub hz: f32,
    /// Vocal pressure (`0..=1`; `0` forms a silent pause).
    pub pressure: f32,
    /// Poppy vocal openness (`0` = warm, `0.35` = hollow, `0.60` = bright, `1` = clear whistle).
    pub openness: f32,
}

impl CueKnot {
    pub const ZERO: Self = Self::new(0.0, 300.0, 0.0, 0.30);

    pub const fn new(ms: f32, hz: f32, pressure: f32, openness: f32) -> Self {
        Self {
            ms,
            hz,
            pressure,
            openness,
        }
    }

    fn valid(self) -> bool {
        in_range(self.ms, 0.0, 5_000.0)
            && in_range(self.hz, 80.0, 2_400.0)
            && in_range(self.pressure, 0.0, 1.0)
            && in_range(self.openness, 0.0, 1.0)
    }
}

/// Two semantic macro shapers (`0..=1`, neutral = `0.5`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Macro {
    /// Warmth / Openness shift: `0` = darker chest murmur .. `0.5` = authored .. `1` = clearer whistle.
    pub material: f32,
    /// Liveliness: `0` = brisk & narrow arc .. `0.5` = authored .. `1` = wider melodic arc & linger.
    pub bounce: f32,
}

impl Default for Macro {
    fn default() -> Self {
        Self {
            material: 0.5,
            bounce: 0.5,
        }
    }
}

/// Context modifiers applied at playback without mutating the stored gesture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifier {
    /// Semitone transposition (`-12..=12`).
    pub semitones: i8,
    /// Calm evening study mode: lowers level and softens openness.
    pub focus: bool,
    /// Disney Principle #1 (Anticipation): prepends a subtle 24 ms vocal intake before downbeat.
    pub anticipate: bool,
}

impl Modifier {
    pub const NONE: Self = Self {
        semitones: 0,
        focus: false,
        anticipate: false,
    };
}

/// Unified Poppy vocal micro-cue patch (`Copy`, zero heap).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CuePatch {
    pub knots: [CueKnot; MAX_CUE_KNOTS],
    pub len: u8,
    pub gain: f32,
    pub macros: Macro,
}

impl CuePatch {
    pub const fn from_knots(slice: &[CueKnot], gain: f32) -> Self {
        let mut knots = [CueKnot::ZERO; MAX_CUE_KNOTS];
        let n = if slice.len() > MAX_CUE_KNOTS {
            MAX_CUE_KNOTS
        } else {
            slice.len()
        };
        let mut i = 0;
        while i < n {
            knots[i] = slice[i];
            i += 1;
        }
        Self {
            knots,
            len: n as u8,
            gain,
            macros: Macro {
                material: 0.5,
                bounce: 0.5,
            },
        }
    }

    pub fn knots(&self) -> &[CueKnot] {
        &self.knots[..self.len as usize]
    }

    pub fn duration_ms(&self) -> f32 {
        if self.len < 2 {
            0.0
        } else {
            self.knots[self.len as usize - 1].ms - self.knots[0].ms
        }
    }

    pub fn valid(&self) -> bool {
        let n = self.len as usize;
        if !(2..=MAX_CUE_KNOTS).contains(&n)
            || !in_range(self.gain, 0.0, 1.0)
            || !in_range(self.macros.material, 0.0, 1.0)
            || !in_range(self.macros.bounce, 0.0, 1.0)
        {
            return false;
        }
        let mut any_active = false;
        for i in 0..n {
            let k = self.knots[i];
            if !k.valid() || (i > 0 && k.ms <= self.knots[i - 1].ms) {
                return false;
            }
            if k.pressure > 0.0 {
                any_active = true;
            }
        }
        any_active
    }

    /// Compile this vocal micro-cue directly into a full `Engine` `Contour`.
    pub fn into_contour(self, seed: u32, modifier: Modifier) -> Result<Contour, Error> {
        if !self.valid() {
            return Err(Error::InvalidParameter);
        }
        let mut c = Contour::new();
        c.level = self.gain * if modifier.focus { 0.82 } else { 1.0 };
        let mut pe = PatchEngine::empty();
        pe.reset(self, None, modifier, 48_000, seed)?;
        let mut ms = 0.0f32;
        for i in 0..pe.len as usize {
            if i > 0 {
                ms += pe.dt_q2[i - 1] as f32 * 0.25;
            }
            let hz = pe.hz_q2[i] as f32 * 0.25;
            let prs = pe.prs[i] as f32 * (1.0 / 255.0);
            let opn = pe.opn[i] as f32 * (1.0 / 255.0);
            let pulse_hz = (12.0 * (1.15 - 0.75 * opn)).clamp(2.0, 24.0);
            c.push(Knot::new(ms, hz, prs, opn, pulse_hz))?;
        }
        Ok(c)
    }

    /// Parse a plain-text gesture line (`poppy.cues`):
    /// `ms hz pressure [openness], ms hz pressure [openness], ... [@gain]`
    pub fn parse_spec(spec: &str) -> Result<Self, Error> {
        let (body, gain) = if let Some((b, g)) = spec.rsplit_once('@') {
            let parsed_g = g
                .trim()
                .parse::<f32>()
                .map_err(|_| Error::InvalidParameter)?;
            (b, parsed_g)
        } else {
            (spec, 0.58)
        };

        let mut knots = [CueKnot::ZERO; MAX_CUE_KNOTS];
        let mut len = 0usize;
        let mut origin: Option<f32> = None;

        for part in body.split(',') {
            let s = part.trim();
            if s.is_empty() {
                continue;
            }
            if len >= MAX_CUE_KNOTS {
                return Err(Error::PhraseFull);
            }
            let mut nums = s.split_whitespace();
            let mut next_f = || -> Result<f32, Error> {
                nums.next()
                    .ok_or(Error::InvalidParameter)?
                    .parse::<f32>()
                    .map_err(|_| Error::InvalidParameter)
            };
            let raw_ms = next_f()?;
            let hz = next_f()?;
            let pressure = next_f()?;
            let openness = if let Some(tok4) = nums.next() {
                let opn = tok4.parse::<f32>().map_err(|_| Error::InvalidParameter)?;
                if nums.next().is_some() {
                    return Err(Error::InvalidParameter);
                }
                opn
            } else {
                0.22 + 0.68 * pressure.clamp(0.0, 1.0)
            };
            let base = *origin.get_or_insert(raw_ms);
            knots[len] = CueKnot::new(raw_ms - base, hz, pressure, openness);
            len += 1;
        }

        let patch = Self {
            knots,
            len: len as u8,
            gain,
            macros: Macro::default(),
        };
        if !patch.valid() {
            return Err(Error::InvalidParameter);
        }
        Ok(patch)
    }
}

impl core::fmt::Display for CuePatch {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for (i, k) in self.knots().iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(
                f,
                "{:.0} {:.0} {:.2} {:.2}",
                k.ms, k.hz, k.pressure, k.openness
            )?;
        }
        write!(f, " @{:.2}", self.gain)
    }
}

const fn ck(ms: f32, hz: f32, pressure: f32, openness: f32) -> CueKnot {
    CueKnot::new(ms, hz, pressure, openness)
}

/// Curated repertoire of calm-tech 7–11 homework guidance & micro-voice cues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorCue {
    StepDone,
    HintNudge,
    TryAgain,
    IdeaChime,
    Solved,
    FocusBell,
}

impl TutorCue {
    pub const ALL: [Self; 6] = [
        Self::StepDone,
        Self::HintNudge,
        Self::TryAgain,
        Self::IdeaChime,
        Self::Solved,
        Self::FocusBell,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::StepDone => "step-done",
            Self::HintNudge => "hint-nudge",
            Self::TryAgain => "try-again",
            Self::IdeaChime => "idea-chime",
            Self::Solved => "solved",
            Self::FocusBell => "focus-bell",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name.trim())
    }

    pub const fn patch(self) -> CuePatch {
        match self {
            Self::StepDone => CuePatch::from_knots(
                &[
                    ck(0.0, 278.0, 0.0, 0.22),
                    ck(26.0, 302.0, 0.76, 0.38),
                    ck(60.0, 290.0, 0.0, 0.30),
                    ck(86.0, 328.0, 0.0, 0.36),
                    ck(116.0, 372.0, 0.88, 0.62),
                    ck(155.0, 356.0, 0.0, 0.45),
                ],
                0.64,
            ),
            Self::HintNudge => CuePatch::from_knots(
                &[
                    ck(0.0, 250.0, 0.0, 0.18),
                    ck(58.0, 238.0, 0.66, 0.28),
                    ck(168.0, 368.0, 0.86, 0.86),
                    ck(225.0, 392.0, 0.0, 0.88),
                ],
                0.56,
            ),
            Self::TryAgain => CuePatch::from_knots(
                &[
                    ck(0.0, 318.0, 0.0, 0.30),
                    ck(40.0, 332.0, 0.82, 0.38),
                    ck(92.0, 304.0, 0.0, 0.24),
                    ck(126.0, 272.0, 0.0, 0.20),
                    ck(172.0, 246.0, 0.72, 0.16),
                    ck(245.0, 214.0, 0.0, 0.08),
                ],
                0.62,
            ),
            Self::IdeaChime => CuePatch::from_knots(
                &[
                    ck(0.0, 296.0, 0.0, 0.30),
                    ck(52.0, 334.0, 0.72, 0.48),
                    ck(154.0, 466.0, 0.88, 0.92),
                    ck(215.0, 484.0, 0.0, 0.90),
                ],
                0.54,
            ),
            Self::Solved => CuePatch::from_knots(
                &[
                    ck(0.0, 268.0, 0.0, 0.24),
                    ck(64.0, 308.0, 0.80, 0.42),
                    ck(128.0, 296.0, 0.0, 0.34),
                    ck(168.0, 336.0, 0.0, 0.54),
                    ck(248.0, 416.0, 0.90, 0.88),
                    ck(335.0, 402.0, 0.0, 0.74),
                ],
                0.64,
            ),
            Self::FocusBell => CuePatch::from_knots(
                &[
                    ck(0.0, 232.0, 0.0, 0.20),
                    ck(78.0, 260.0, 0.76, 0.36),
                    ck(235.0, 242.0, 0.58, 0.24),
                    ck(340.0, 226.0, 0.0, 0.12),
                ],
                0.58,
            ),
        }
    }

    pub const fn default_modifier(self) -> Modifier {
        match self {
            Self::Solved => Modifier {
                semitones: 0,
                focus: false,
                anticipate: true,
            },
            _ => Modifier::NONE,
        }
    }
}

/// Validate a plain-text `.cues` bank (`name: ms hz pressure [openness], ... @gain`).
pub fn validate_cue_bank(bank: &str) -> Result<usize, Error> {
    let mut count = 0usize;
    for line in bank.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, spec) = line.split_once(':').ok_or(Error::InvalidParameter)?;
        if name.trim().is_empty() {
            return Err(Error::InvalidParameter);
        }
        CuePatch::parse_spec(spec)?;
        count += 1;
    }
    Ok(count)
}

/// Look up a named `CuePatch` inside a `.cues` bank, falling back to `TutorCue` built-ins.
pub fn lookup_cue_patch(bank: &str, name: &str) -> Option<CuePatch> {
    let target = name.trim();
    for line in bank.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((n, spec)) = line.split_once(':')
            && n.trim() == target
            && let Ok(patch) = CuePatch::parse_spec(spec)
        {
            return Some(patch);
        }
    }
    TutorCue::parse(target).map(TutorCue::patch)
}

const OCTAVE_SEMI: [f32; 12] = [
    1.0,
    1.059_463_1,
    1.122_462,
    1.189_207_1,
    1.259_921,
    1.334_839_8,
    core::f32::consts::SQRT_2,
    1.498_307_1,
    1.587_401_1,
    1.681_792_8,
    1.781_797_4,
    1.887_748_6,
];

#[inline]
fn semi_mul(semi: i32) -> f32 {
    let clamped = semi.clamp(-24, 24) + 24;
    let oct = (clamped / 12) as usize;
    let note = (clamped % 12) as usize;
    const OCT_SCALE: [f32; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];
    OCT_SCALE[oct] * OCTAVE_SEMI[note]
}

#[inline]
fn poppy_voice_sample(carrier: u32, hz: f32, openness: f32, fs: f32) -> f32 {
    let mut h4 = openness_harmonics(openness.clamp(0.0, 1.0));
    let mut presence = (0.13 - 0.00016 * hz).clamp(0.035, 0.12);
    tune_for_speaker(&mut h4, &mut presence, hz);
    let sum = (h4[0] + h4[1] + h4[2] + h4[3] + presence).max(1.0);
    let inv_sum = 1.0 / sum;
    let nyq_top = 0.46 * fs;
    let inv_band = 1.0 / (0.08 * fs);
    let band = |mult: f32| ((nyq_top - mult * hz) * inv_band).clamp(0.0, 1.0);

    let mut v = h4[0] * band(1.0) * sin_u32(carrier)
        + h4[1] * band(2.0) * sin_u32(carrier.wrapping_shl(1))
        + h4[2] * band(3.0) * sin_u32(carrier.wrapping_mul(3))
        + h4[3] * band(4.0) * sin_u32(carrier.wrapping_shl(2));
    v += presence
        * (0.7 * band(5.0) * sin_u32(carrier.wrapping_mul(5))
            + 0.3 * band(9.0) * sin_u32(carrier.wrapping_mul(9)));
    v * inv_sum
}

/// Compact polyphonic runtime renderer for a `CuePatch` (`56` bytes, zero heap, chunk-invariant).
#[derive(Clone, Copy)]
pub struct PatchEngine {
    rng: Random,
    carrier: u32,
    dt_q2: [u16; MAX_CUE_KNOTS - 1],
    hz_q2: [u16; MAX_CUE_KNOTS],
    pos: u16,
    seg_frames: u16,
    pickup_rem: u16,
    trem_q: u16,
    vib_q: u16,
    prs: [u8; MAX_CUE_KNOTS],
    opn: [u8; MAX_CUE_KNOTS],
    seg: u8,
    len: u8,
    master_q: u8,
    flags: u8,
}

impl PatchEngine {
    pub const fn empty() -> Self {
        Self {
            rng: Random(1),
            carrier: 0,
            dt_q2: [0; MAX_CUE_KNOTS - 1],
            hz_q2: [1200; MAX_CUE_KNOTS],
            pos: 0,
            seg_frames: 0,
            pickup_rem: 0,
            trem_q: 0,
            vib_q: 0,
            prs: [0; MAX_CUE_KNOTS],
            opn: [80; MAX_CUE_KNOTS],
            seg: 0,
            len: 0,
            master_q: 128,
            flags: PFLAG_RATE_48K,
        }
    }

    pub fn new(
        patch: CuePatch,
        macros: Option<Macro>,
        modifier: Modifier,
        sample_rate: u32,
        seed: u32,
    ) -> Result<Self, Error> {
        let mut pe = Self::empty();
        pe.reset(patch, macros, modifier, sample_rate, seed)?;
        Ok(pe)
    }

    pub fn reset(
        &mut self,
        mut patch: CuePatch,
        macros: Option<Macro>,
        modifier: Modifier,
        sample_rate: u32,
        seed: u32,
    ) -> Result<(), Error> {
        if let Some(m) = macros {
            patch.macros = m;
        }
        if !patch.valid() || !matches!(sample_rate, 44_100 | 48_000) {
            return Err(Error::InvalidParameter);
        }

        // Coherent phrase-level deformation (`register`, `span`, `rubato`).
        let mut rng = Random::new(seed ^ 0x6c8e_9cf5);
        let vary = if seed == 1 { 0.0 } else { 1.0 };
        let live = patch.macros.bounce;
        let open_bias =
            (patch.macros.material - 0.5) * 0.45 - if modifier.focus { 0.16 } else { 0.0 };

        let reg_scale = (1.0 + vary * 0.09 * rng.signed()) * semi_mul(modifier.semitones as i32);
        let span = ((0.72 + 0.56 * live) * (1.0 + vary * 0.22 * rng.signed())).clamp(0.55, 1.55);
        let linger = vary * 0.18 * rng.signed();
        let tempo = (0.78 + 0.44 * live)
            * (1.0 + vary * 0.14 * rng.signed())
            * if modifier.focus { 0.94 } else { 1.0 };

        let n = patch.len as usize;
        let total_ms = (patch.knots[n - 1].ms - patch.knots[0].ms).max(1.0);
        let root_hz = patch.knots[0].hz;

        let mut warped_ms = [0.0f32; MAX_CUE_KNOTS];
        for i in 0..n {
            let k = patch.knots[i];
            let u = (k.ms - patch.knots[0].ms) / total_ms;
            let w = (u + linger * u * (1.0 - u)).clamp(0.0, 1.0);
            warped_ms[i] = if i == 0 {
                0.0
            } else {
                (w * total_ms * tempo).max(warped_ms[i - 1] + 2.0)
            };

            let ratio = k.hz / root_hz;
            let shaped = (1.0 + span * (ratio - 1.0)).max(0.40);
            let hz = (root_hz * reg_scale * shaped * (1.0 + vary * 0.03 * rng.signed()))
                .clamp(90.0, 2600.0);
            self.hz_q2[i] = (hz * 4.0 + 0.5) as u16;

            let p_val = if k.pressure <= 0.0 {
                0.0
            } else {
                (k.pressure * (1.0 - vary * 0.08 * rng.unit())).clamp(0.02, 1.0)
            };
            self.prs[i] = (p_val * 255.0 + 0.5) as u8;

            let opn = (k.openness + open_bias + vary * 0.05 * rng.signed()).clamp(0.0, 1.0);
            self.opn[i] = (opn * 255.0 + 0.5) as u8;
        }
        for i in 0..n - 1 {
            let dt = (warped_ms[i + 1] - warped_ms[i]).clamp(1.0, 1000.0);
            self.dt_q2[i] = (dt * 4.0 + 0.5) as u16;
        }

        let mut flags = if sample_rate == 48_000 {
            PFLAG_RATE_48K
        } else {
            0
        };
        if modifier.anticipate {
            flags |= PFLAG_ANTICIPATE;
        }
        let master = patch.gain * if modifier.focus { 0.82 } else { 1.0 };

        self.rng = rng;
        self.carrier = 0;
        self.flags = flags;
        self.pickup_rem = self.pickup_tot();
        self.trem_q = 0;
        self.vib_q = 0;
        self.seg = 0;
        self.len = patch.len;
        self.master_q = (master.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.begin_seg();
        Ok(())
    }

    #[inline(always)]
    fn rate_48k(&self) -> bool {
        (self.flags & PFLAG_RATE_48K) != 0
    }

    #[inline(always)]
    fn pickup_tot(&self) -> u16 {
        if (self.flags & PFLAG_ANTICIPATE) == 0 {
            0
        } else if self.rate_48k() {
            1152
        } else {
            1058
        }
    }

    fn seg_frames_for(&self, i: usize) -> u16 {
        let fs = if self.rate_48k() { 48_000.0 } else { 44_100.0 };
        let ms = self.dt_q2[i] as f32 * 0.25;
        ((ms * 0.001 * fs) + 0.5).clamp(1.0, 65000.0) as u16
    }

    fn is_seg_silent(&self, i: usize) -> bool {
        self.prs[i] == 0 && self.prs[i + 1] == 0
    }

    fn begin_seg(&mut self) {
        if (self.seg as usize) + 1 >= self.len as usize {
            self.pos = 0;
            self.seg_frames = 0;
            return;
        }
        let idx = self.seg as usize;
        self.pos = 0;
        self.seg_frames = self.seg_frames_for(idx);
        if !self.is_seg_silent(idx) && (idx == 0 || self.is_seg_silent(idx - 1)) {
            self.carrier = 0;
            self.trem_q = 0;
            self.vib_q = 0;
        }
    }

    pub fn stop(&mut self) {
        self.pickup_rem = 0;
        self.seg = self.len;
        self.pos = 0;
        self.seg_frames = 0;
    }

    pub fn is_finished(&self) -> bool {
        self.pickup_rem == 0 && (self.len < 2 || (self.seg as usize) + 1 >= self.len as usize)
    }

    pub fn remaining_samples(&self) -> usize {
        if self.is_finished() {
            return 0;
        }
        let mut rem =
            self.pickup_rem as usize + (self.seg_frames.saturating_sub(self.pos)) as usize;
        for i in (self.seg as usize + 1)..(self.len as usize).saturating_sub(1) {
            rem += self.seg_frames_for(i) as usize;
        }
        rem
    }

    pub fn total_samples(&self) -> usize {
        if self.len < 2 {
            return 0;
        }
        let mut tot = self.pickup_tot() as usize;
        for i in 0..self.len as usize - 1 {
            tot += self.seg_frames_for(i) as usize;
        }
        tot
    }

    pub fn impact_sample(&self) -> u32 {
        self.pickup_tot() as u32
    }

    pub fn fill(&mut self, output: &mut [i16]) -> usize {
        output.fill(0);
        self.mix_into(output, 1.0)
    }

    pub fn mix_into(&mut self, output: &mut [i16], bus_gain: f32) -> usize {
        if self.is_finished() || output.is_empty() {
            return 0;
        }
        let pickup_tot = self.pickup_tot();
        let (fs, phase_scale) = if self.rate_48k() {
            (48_000.0f32, TURN_SCALE / 48_000.0)
        } else {
            (44_100.0f32, TURN_SCALE / 44_100.0)
        };
        let master = (self.master_q as f32 * (1.0 / 255.0)) * bus_gain;
        let inv_atk = 1.0 / (0.003 * fs);
        let inv_rel = 1.0 / (0.005 * fs);

        let mut written = 0usize;
        for slot in output.iter_mut() {
            if self.is_finished() {
                break;
            }

            let breath = self.rng.signed();

            let val = if self.pickup_rem > 0 {
                let done = pickup_tot - self.pickup_rem;
                let pu = done as f32 / pickup_tot.max(1) as f32;
                let win = smooth((pu * 2.6).min(1.0)) * smooth(((1.0 - pu) * 2.6).min(1.0));
                let hz0 = self.hz_q2[0] as f32 * 0.25 * (0.80 + 0.08 * pu);
                let inc = (hz0 * phase_scale + 0.5) as u32;
                let v = poppy_voice_sample(self.carrier, hz0, 0.20, fs);
                self.carrier = self.carrier.wrapping_add(inc);
                self.pickup_rem -= 1;
                if done == 0 {
                    0.0
                } else {
                    0.22 * win * master * (0.76 * v + 0.010 * breath)
                }
            } else {
                let idx = self.seg as usize;
                let silent = self.is_seg_silent(idx);
                let is_first_sample = pickup_tot == 0 && idx == 0 && self.pos == 0;
                let is_last_sample =
                    idx + 2 == self.len as usize && self.pos + 1 >= self.seg_frames;

                let sample_v = if silent || is_first_sample || is_last_sample {
                    0.0
                } else {
                    let u = if self.seg_frames > 1 {
                        self.pos as f32 / (self.seg_frames - 1) as f32
                    } else {
                        1.0
                    };
                    let s = smooth(u);
                    let ha = self.hz_q2[idx] as f32 * 0.25;
                    let hb = self.hz_q2[idx + 1] as f32 * 0.25;
                    let pa = self.prs[idx] as f32 * (1.0 / 255.0);
                    let pb = self.prs[idx + 1] as f32 * (1.0 / 255.0);
                    let oa = self.opn[idx] as f32 * (1.0 / 255.0);
                    let ob = self.opn[idx + 1] as f32 * (1.0 / 255.0);

                    let prs = pa + (pb - pa) * s;
                    let opn = oa + (ob - oa) * s;

                    let vib_ph = self.vib_q as f32 * (1.0 / 65536.0);
                    let hz =
                        ((ha + (hb - ha) * s) * (1.0 + 0.016 * sin(vib_ph))).clamp(80.0, 2800.0);
                    let inc = (hz * phase_scale + 0.5) as u32;

                    let onset = idx == 0 || self.is_seg_silent(idx - 1);
                    let offset = idx + 2 >= self.len as usize || self.is_seg_silent(idx + 1);
                    let atk = if onset {
                        smooth((self.pos as f32 * inv_atk).min(1.0))
                    } else {
                        1.0
                    };
                    let rel = if offset {
                        smooth(((self.seg_frames - 1 - self.pos) as f32 * inv_rel).min(1.0))
                    } else {
                        1.0
                    };

                    let mut out_s = 0.0f32;
                    if prs > 1e-4 {
                        let trem_ph = self.trem_q as f32 * (1.0 / 65536.0);
                        let pulse_hz = 12.5 * (1.15 - 0.75 * opn);
                        let pv = 0.5 + 0.5 * sin(trem_ph);
                        let asym = if trem_ph < 0.16 {
                            smooth(trem_ph * (1.0 / 0.16))
                        } else {
                            let r = (1.0 - trem_ph) * (1.0 / 0.84);
                            r * r
                        };
                        let packet = pv * pv + 0.60 * (asym - pv * pv);
                        let p_depth = (0.68 * (1.0 - 0.65 * opn)).clamp(0.14, 0.72);
                        let pulse = 1.0 - p_depth + p_depth * packet;
                        let v = poppy_voice_sample(self.carrier, hz, opn, fs);
                        out_s = 0.70 * prs * pulse * (v + 0.004 * breath);
                        self.trem_q = self.trem_q.wrapping_add((pulse_hz * 65536.0 / fs) as u16);
                    }
                    self.carrier = self.carrier.wrapping_add(inc);
                    self.vib_q = self.vib_q.wrapping_add((5.8 * 65536.0 / fs) as u16);
                    out_s * atk * rel * master
                };

                self.pos += 1;
                if self.pos >= self.seg_frames {
                    self.seg += 1;
                    self.begin_seg();
                }
                sample_v
            };

            let existing = *slot as f32 * (1.0 / 32767.0);
            *slot = (soft_clip(existing + val) * 32767.0) as i16;
            written += 1;
        }
        written
    }
}

#[inline(always)]
pub(crate) fn soft_clip(x: f32) -> f32 {
    let ax = x.abs();
    if ax <= 0.73 {
        x
    } else if ax >= 1.23 {
        x.signum() * 0.98
    } else {
        let over = ax - 0.73;
        x.signum() * (0.73 + over - over * over)
    }
}
