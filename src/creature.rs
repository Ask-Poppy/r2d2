//! Poppy's self-aware firmware body & homework-tutor director: events in, PCM + sync out.
//!
//! Tracks engagement, idle time, posture (asleep, idle, awake, listening, thinking),
//! and calm focus mode without a hidden clock or heap—following Poppy's calm-technology
//! principle of *restraint, not escalation* (no streaks or reward spam).
//! Mixes voice motifs and two polyphonic cue slots simultaneously (Disney's
//! *overlapping action*), with 5 ms interrupt crossfades, sample-accurate haptic
//! and visual `SyncEvent` markers, and optional `poppy.character` takes (< 800 B SRAM).
use crate::{
    Act, Config, Cue, CueConfig, CueEngine, CuePatch, Engine, Error, Intent, Key, Modifier, Mood,
    PatchEngine, Random, TutorCue, in_range,
};

/// Hardware haptic impulse categories emitted alongside audio cues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticKind {
    Press,
    Release,
    Tick,
    ConfirmTap,
    WarmChime,
    GentleNudge,
    ResetPulse,
}

/// Expressive eye/LED animation triggers (inspired by Lil Guy's *Lark* & Anki's `vic-anim`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualKind {
    WakeGlow,
    Blink,
    ListenPerk,
    ThinkPulse,
    Nod,
    WarmSmile,
    GentleWiggle,
    AlertFlash,
    SleepFade,
}

/// Synchronized non-audio keyframe emitted by `Creature` for firmware haptics and display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncKind {
    Haptic(HapticKind),
    Visual(VisualKind),
}

/// Sample-indexed hardware sync event (`4` bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncEvent {
    /// Sample offset from the moment queued (`0` = immediate, `>0` = delayed after anticipation pickup).
    pub sample_offset: u16,
    pub kind: SyncKind,
}

/// Stable vocal identity, separate from the moment's intent.
#[derive(Clone, Copy, Debug)]
pub struct Personality {
    /// Natural register multiplier, 0.75..1.25.
    pub register: f32,
    /// Harmonic warmth/colour, 0..1; default 0.7.
    pub warmth: f32,
    /// Pitch animation, 0..1; default 0.5.
    pub liveliness: f32,
}

impl Default for Personality {
    fn default() -> Self {
        Self {
            register: 1.0,
            warmth: 0.7,
            liveliness: 0.5,
        }
    }
}

impl Personality {
    fn valid(self) -> bool {
        in_range(self.register, 0.75, 1.25)
            && in_range(self.warmth, 0., 1.)
            && in_range(self.liveliness, 0., 1.)
    }

    fn config(self, intensity: f32, sample_rate: u32, seed: u32) -> Config {
        let emphasis = intensity.clamp(0., 1.) - 0.5;
        Config {
            sample_rate,
            pitch: (self.register * (1. + 0.12 * emphasis)).clamp(0.5, 2.0),
            speed: (1. + 0.24 * emphasis).clamp(0.5, 2.0),
            character: (self.warmth + 0.16 * emphasis).clamp(0., 1.),
            warble: (0.5 + self.liveliness + 0.45 * emphasis).clamp(0., 2.),
            gain: 1.0,
            seed,
        }
    }
}

/// Physical & conversational events Poppy reacts to in firmware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Wake,
    Touched,
    /// Instant tactile click (capacitive touch press).
    TouchClick,
    /// Instant tactile thump (capacitive touch release).
    TouchDown,
    /// Picked up / shaken (startled physical reaction).
    Shaken,
    /// Shaking its head (playful refusal / brushing something off).
    HeadShake,
    Listening,
    /// Hold a quiet, varied, fading murmur until `Reply` or another event.
    Thinking,
    Reply,
    Error,
    Success,
    Alert,
    /// Quiet idle stretch (soft yawn if idle long enough; stays quiet if recent).
    Idle,
    /// Turning itself off after being idle (soft contextual goodbye).
    Sleep,
    /// Plugged in to charge: electric perk when awake, soft chime when asleep/idle.
    Charging,
}

impl Event {
    pub const ALL: [Self; 15] = [
        Self::Wake,
        Self::Touched,
        Self::TouchClick,
        Self::TouchDown,
        Self::Shaken,
        Self::HeadShake,
        Self::Listening,
        Self::Thinking,
        Self::Reply,
        Self::Error,
        Self::Success,
        Self::Alert,
        Self::Idle,
        Self::Sleep,
        Self::Charging,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Wake => "wake",
            Self::Touched => "touched",
            Self::TouchClick => "touch-click",
            Self::TouchDown => "touch-down",
            Self::Shaken => "shaken",
            Self::HeadShake => "head-shake",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Reply => "reply",
            Self::Error => "error",
            Self::Success => "success",
            Self::Alert => "alert",
            Self::Idle => "idle",
            Self::Sleep => "sleep",
            Self::Charging => "charging",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }
}

/// Poppy's current self-aware posture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    Asleep,
    Idle,
    Awake,
    Listening,
    Thinking,
}

/// Inner state, exposed for firmware inspection, previews, and tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mind {
    /// Jumps on interaction, decays over ~60 s; shapes energy and brightness.
    pub engagement: f32,
    /// Current posture (asleep, idle, awake, listening, thinking).
    pub posture: Posture,
    /// Milliseconds since the last active interaction.
    pub idle_ms: u32,
    /// Last vocal act chosen; `None` for a tactile cue, hummed take, or restraint.
    pub act: Option<Act>,
}

#[derive(Clone, Copy)]
enum Take {
    Act(Act, u8, u16, u16),
    Sung(Event, u16, u8),
}

impl Take {
    fn from_intent(intent: Intent) -> Self {
        let eq = (intent.energy.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let d_ms = (intent.duration_ms.clamp(0.0, 60_000.0) + 0.5) as u16;
        let r_hz = (intent.register_hz.clamp(0.0, 60_000.0) + 0.5) as u16;
        Self::Act(intent.act, eq, d_ms, r_hz)
    }
}

#[derive(Clone, Copy)]
enum Overlay {
    Empty,
    Builtin(CueEngine),
    Patch(PatchEngine),
}

impl Overlay {
    fn is_finished(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Builtin(c) => c.is_finished(),
            Self::Patch(p) => p.is_finished(),
        }
    }

    fn remaining(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Builtin(c) => c.remaining_samples(),
            Self::Patch(p) => p.remaining_samples(),
        }
    }

    fn mix_into(&mut self, out: &mut [i16]) -> usize {
        let n = match self {
            Self::Empty => 0,
            Self::Builtin(c) => c.mix_into(out),
            Self::Patch(p) => p.mix_into(out, 1.0),
        };
        if self.is_finished() {
            *self = Self::Empty;
        }
        n
    }
}

const CFLAG_THINKING: u8 = 4;
const CFLAG_FOCUS: u8 = 8;
const CFLAG_RATE_48K: u8 = 16;

/// Unified, allocation-free Poppy voice + polyphonic cue engine for ESP32-S3 firmware (< 800 B).
pub struct Creature {
    character: &'static str,
    engine: Engine,
    overlays: [Overlay; 2],
    personality: Personality,
    mind: Mind,
    next: Option<(Take, u8)>,
    rng: Random,
    now_ms: u32,
    touch_cool_ms: u16,
    idle_cool_ms: u16,
    rest: u16,
    fade: u16,
    thinking_loops: u16,
    sync_q: [SyncEvent; 4],
    last_sung: Option<(Event, u16)>,
    last_variant: Option<(Act, u8)>,
    gain_q: u8,
    flags: u8,
    sync_head: u8,
    sync_len: u8,
}

impl Creature {
    pub fn new(seed: u32, personality: Personality, sample_rate: u32) -> Result<Self, Error> {
        if !matches!(sample_rate, 44_100 | 48_000) || !personality.valid() {
            return Err(Error::InvalidParameter);
        }
        let flags = if sample_rate == 48_000 {
            CFLAG_RATE_48K
        } else {
            0
        };
        Ok(Self {
            character: "",
            engine: Engine::empty(),
            overlays: [Overlay::Empty; 2],
            personality,
            mind: Mind {
                engagement: 0.,
                posture: Posture::Asleep,
                idle_ms: 0,
                act: None,
            },
            next: None,
            rng: Random::new(seed ^ 0x51ed_270b),
            now_ms: 0,
            touch_cool_ms: 0,
            idle_cool_ms: 0,
            rest: 0,
            fade: 0,
            thinking_loops: 0,
            sync_q: [SyncEvent {
                sample_offset: 0,
                kind: SyncKind::Visual(VisualKind::Blink),
            }; 4],
            last_sung: None,
            last_variant: None,
            gain_q: 255,
            flags,
            sync_head: 0,
            sync_len: 0,
        })
    }

    #[inline(always)]
    fn sample_rate(&self) -> u32 {
        if (self.flags & CFLAG_RATE_48K) != 0 {
            48_000
        } else {
            44_100
        }
    }

    /// Load a creature with optional performed takes from a character file.
    /// Every line is validated upfront so playback can never fail later.
    pub fn with_character(
        seed: u32,
        personality: Personality,
        sample_rate: u32,
        character: &'static str,
    ) -> Result<Self, Error> {
        let mut creature = Self::new(seed, personality, sample_rate)?;
        for line in character.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, list) = line.split_once(':').ok_or(Error::InvalidParameter)?;
            Event::parse(name.trim()).ok_or(Error::InvalidParameter)?;
            creature.engine.reset_keys(keys(list), Config::default())?;
        }
        creature.engine.stop();
        creature.character = character;
        Ok(creature)
    }

    pub fn mind(&self) -> Mind {
        self.mind
    }

    /// Enable or disable calm kitchen-table / evening study focus mode.
    pub fn set_focus(&mut self, focus: bool) {
        if focus {
            self.flags |= CFLAG_FOCUS;
        } else {
            self.flags &= !CFLAG_FOCUS;
        }
    }

    pub fn focus(&self) -> bool {
        (self.flags & CFLAG_FOCUS) != 0
    }

    /// Poll the next hardware haptic or eye/LED sync marker queued by events/cues.
    pub fn poll_sync(&mut self) -> Option<SyncEvent> {
        if self.sync_len == 0 {
            return None;
        }
        let ev = self.sync_q[self.sync_head as usize];
        self.sync_head = (self.sync_head + 1) & 3;
        self.sync_len -= 1;
        Some(ev)
    }

    fn push_sync(&mut self, sample_offset: u16, kind: SyncKind) {
        if self.sync_len == 4 {
            self.sync_head = (self.sync_head + 1) & 3;
            self.sync_len -= 1;
        }
        let idx = ((self.sync_head + self.sync_len) & 3) as usize;
        self.sync_q[idx] = SyncEvent {
            sample_offset,
            kind,
        };
        self.sync_len += 1;
    }

    fn spawn_overlay(&mut self, ov: Overlay) {
        for slot in &mut self.overlays {
            if slot.is_finished() {
                *slot = ov;
                return;
            }
        }
        let steal = if self.overlays[0].remaining() <= self.overlays[1].remaining() {
            0
        } else {
            1
        };
        self.overlays[steal] = ov;
    }

    /// True when nothing is sounding or pending. `Thinking` never finishes by itself.
    pub fn is_finished(&self) -> bool {
        self.overlays.iter().all(Overlay::is_finished)
            && self.engine.is_finished()
            && (self.flags & CFLAG_THINKING) == 0
            && self.next.is_none()
    }

    /// Express any intent directly (for stories, games, or custom firmware actions).
    pub fn express(&mut self, intent: Intent) -> Result<(), Error> {
        if !intent.valid() {
            return Err(Error::InvalidParameter);
        }
        self.flags &= !CFLAG_THINKING;
        self.mind.act = Some(intent.act);
        self.schedule(Take::from_intent(intent), 1.0);
        Ok(())
    }

    /// Trigger a built-in tactile cue on a polyphonic overlay slot (mixes over active voice).
    pub fn cue(&mut self, cue: Cue) {
        let seed = self.rng.next_u32();
        let (pitch, speed, gain) = match cue {
            Cue::TouchClick => (1.25, 1.5, 1.0),
            Cue::TouchDown => (1.0, 2.0, 0.5),
            Cue::LoadingTick => {
                let p = match seed % 3 {
                    0 => 1.00,
                    1 => 1.05,
                    _ => 1.10,
                };
                (p, 1.0, 1.0)
            }
            Cue::Confirm | Cue::ResetWarn => (1.0, 1.0, 1.0),
        };
        if let Ok(eng) = CueEngine::new(
            cue,
            CueConfig {
                sample_rate: self.sample_rate(),
                pitch,
                speed,
                gain,
                seed,
            },
        ) {
            self.spawn_overlay(Overlay::Builtin(eng));
            let haptic = match cue {
                Cue::TouchClick => HapticKind::Press,
                Cue::TouchDown => HapticKind::Release,
                Cue::LoadingTick => HapticKind::Tick,
                Cue::Confirm => HapticKind::ConfirmTap,
                Cue::ResetWarn => HapticKind::ResetPulse,
            };
            self.push_sync(0, SyncKind::Haptic(haptic));
        }
        self.mind.act = None;
    }

    /// Trigger any parametric `CuePatch` on a polyphonic overlay slot, returning its impact sample offset.
    pub fn play_patch(&mut self, patch: CuePatch, mut modifier: Modifier) -> Result<u16, Error> {
        if self.focus() {
            modifier.focus = true;
        }
        let seed = self.rng.next_u32() | 2;
        let eng = PatchEngine::new(patch, None, modifier, self.sample_rate(), seed)?;
        let impact = eng.impact_sample().min(u16::MAX as u32) as u16;
        self.spawn_overlay(Overlay::Patch(eng));
        Ok(impact)
    }

    /// Trigger a calm-tech 7–11 homework tutor cue on the polyphonic mixer with synced haptic & visual markers.
    pub fn tutor_cue(&mut self, cue: TutorCue, now_ms: u32) {
        self.advance_clock(now_ms);
        let modifier = cue.default_modifier();
        if let Ok(impact) = self.play_patch(cue.patch(), modifier) {
            match cue {
                TutorCue::StepDone => {
                    self.push_sync(impact, SyncKind::Haptic(HapticKind::ConfirmTap));
                    self.push_sync(impact, SyncKind::Visual(VisualKind::Nod));
                }
                TutorCue::HintNudge => {
                    self.push_sync(impact, SyncKind::Haptic(HapticKind::GentleNudge));
                    self.push_sync(impact, SyncKind::Visual(VisualKind::ListenPerk));
                }
                TutorCue::TryAgain => {
                    self.push_sync(impact, SyncKind::Haptic(HapticKind::GentleNudge));
                    self.push_sync(impact, SyncKind::Visual(VisualKind::GentleWiggle));
                }
                TutorCue::IdeaChime | TutorCue::Solved => {
                    self.push_sync(impact, SyncKind::Haptic(HapticKind::WarmChime));
                    self.push_sync(impact, SyncKind::Visual(VisualKind::WarmSmile));
                }
                TutorCue::FocusBell => {
                    self.push_sync(impact, SyncKind::Visual(VisualKind::WakeGlow));
                }
            }
        }
    }

    fn advance_clock(&mut self, now_ms: u32) {
        let dt_ms = now_ms.wrapping_sub(self.now_ms);
        self.now_ms = now_ms;
        let dt = dt_ms as f32 * 0.001;
        self.mind.engagement /= 1. + dt / 60.;
        self.mind.idle_ms = self.mind.idle_ms.saturating_add(dt_ms);
        let step = dt_ms.min(u16::MAX as u32) as u16;
        self.touch_cool_ms = self.touch_cool_ms.saturating_sub(step);
        self.idle_cool_ms = self.idle_cool_ms.saturating_sub(step);
    }

    /// `now_ms` is any monotonic millisecond clock (wrapping is fine).
    pub fn event(&mut self, event: Event, now_ms: u32) {
        self.advance_clock(now_ms);

        // Tactile micro-cues & USB plug-in fire immediately without interrupting voice posture.
        match event {
            Event::TouchClick => {
                self.cue(Cue::TouchClick);
                return;
            }
            Event::TouchDown => {
                self.cue(Cue::TouchDown);
                return;
            }
            Event::Charging => {
                self.push_sync(0, SyncKind::Visual(VisualKind::WakeGlow));
                if self.engine.is_finished() {
                    self.cue(Cue::Confirm);
                } else {
                    self.push_sync(0, SyncKind::Haptic(HapticKind::Press));
                }
                return;
            }
            _ => {}
        }

        if event != Event::Thinking {
            self.flags &= !CFLAG_THINKING;
        }

        let lift = |v: f32, by: f32| v + by * (1. - v);
        let act = |act, energy: f32| Take::from_intent(Intent::new(act, energy.clamp(0., 1.)));
        let was_asleep = self.mind.posture == Posture::Asleep;
        let was_idle = self.mind.posture == Posture::Idle || self.mind.idle_ms > 45_000;

        let take = match event {
            Event::Wake => {
                let energy = if was_asleep { 0.42 } else { 0.58 };
                self.mind.engagement = lift(self.mind.engagement, 0.55);
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::WakeGlow));
                act(Act::Hello, energy)
            }
            Event::Touched => {
                let repeated = self.touch_cool_ms > 0;
                self.touch_cool_ms = 2000;
                self.mind.engagement = lift(self.mind.engagement, 0.25);
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                if repeated {
                    self.mind.act = None;
                    return;
                }
                self.push_sync(0, SyncKind::Visual(VisualKind::Blink));
                act(Act::Acknowledge, 0.3 + 0.5 * self.mind.engagement)
            }
            Event::Shaken => {
                self.mind.engagement = lift(self.mind.engagement, 0.5);
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::GentleWiggle));
                act(Act::Play(Mood::Shaken), 0.85)
            }
            Event::HeadShake => {
                self.mind.engagement = lift(self.mind.engagement, 0.2);
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::GentleWiggle));
                act(Act::HeadShake, 0.45 + 0.35 * self.mind.engagement)
            }
            Event::Listening => {
                self.mind.engagement = lift(self.mind.engagement, 0.2);
                self.mind.posture = Posture::Listening;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::ListenPerk));
                act(Act::Listening, 0.3 + 0.5 * self.mind.engagement)
            }
            Event::Thinking => {
                self.mind.posture = Posture::Thinking;
                self.mind.idle_ms = 0;
                self.flags |= CFLAG_THINKING;
                self.thinking_loops = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::ThinkPulse));
                self.thinking_voice()
            }
            Event::Reply => {
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::Nod));
                Take::from_intent(Intent {
                    duration_ms: 320.,
                    ..Intent::new(Act::Acknowledge, 0.55)
                })
            }
            Event::Error => {
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::GentleWiggle));
                act(Act::Oops, 0.38)
            }
            Event::Success => {
                self.mind.engagement = lift(self.mind.engagement, 0.3);
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::WarmSmile));
                act(Act::GotIt, 0.45 + 0.45 * self.mind.engagement)
            }
            Event::Alert => {
                self.mind.posture = Posture::Awake;
                self.mind.idle_ms = 0;
                self.push_sync(0, SyncKind::Visual(VisualKind::AlertFlash));
                act(Act::Alert, 0.88)
            }
            Event::Idle => {
                let too_soon = self.idle_cool_ms > 0;
                self.mind.posture = Posture::Idle;
                if too_soon {
                    self.mind.act = None;
                    return;
                }
                self.idle_cool_ms = 30_000;
                act(Act::Play(Mood::Yawn), 0.14)
            }
            Event::Sleep => {
                let energy = if was_idle {
                    0.12
                } else {
                    0.22 + 0.35 * self.mind.engagement
                };
                self.mind.engagement *= 0.2;
                self.mind.posture = Posture::Asleep;
                self.push_sync(0, SyncKind::Visual(VisualKind::SleepFade));
                act(Act::Goodbye, energy)
            }
            Event::TouchClick | Event::TouchDown | Event::Charging => unreachable!(),
        };

        let take = self.performed(event, take);
        self.mind.act = match take {
            Take::Act(act, ..) => Some(act),
            Take::Sung(..) => None,
        };
        let mut gain = match event {
            Event::Thinking => 0.55,
            Event::Idle => 0.72,
            Event::Sleep if was_idle => 0.78,
            _ => 1.0,
        };
        if self.focus() {
            gain *= 0.85;
        }
        self.schedule(take, gain);
    }

    fn schedule(&mut self, take: Take, gain: f32) {
        if self.engine.is_finished() && self.fade == 0 {
            self.start(take, gain);
        } else {
            let g_q = (gain.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            self.next = Some((take, g_q));
            self.fade = self.fade.max(self.fade_len());
        }
    }

    /// Streams source-level PCM, mixing active voice and up to 2 simultaneous cue overlays.
    /// Returns valid sample count; zeroes the rest.
    pub fn fill(&mut self, out: &mut [i16]) -> usize {
        let mut i = 0;
        while i < out.len() {
            let voice_gain = self.gain_q as f32 * (1.0 / 255.0);
            if self.fade > 0 {
                let n = (self.fade as usize).min(out.len() - i);
                let total = self.fade_len() as f32;
                self.engine.fill(&mut out[i..i + n]);
                for (k, s) in out[i..i + n].iter_mut().enumerate() {
                    let ramp = (self.fade as f32 - k as f32) / total;
                    *s = (*s as f32 * voice_gain * ramp) as i16;
                }
                self.fade -= n as u16;
                i += n;
                if self.fade == 0
                    && let Some((take, g_q)) = self.next.take()
                {
                    self.start(take, g_q as f32 * (1.0 / 255.0));
                }
            } else if !self.engine.is_finished() {
                let n = self.engine.fill(&mut out[i..]);
                for s in &mut out[i..i + n] {
                    *s = (*s as f32 * voice_gain) as i16;
                }
                i += n;
            } else if (self.flags & CFLAG_THINKING) != 0 {
                if self.rest > 0 {
                    let n = (self.rest as usize).min(out.len() - i);
                    out[i..i + n].fill(0);
                    self.rest -= n as u16;
                    i += n;
                } else {
                    self.thinking_loops = self.thinking_loops.saturating_add(1);
                    let loops = self.thinking_loops;
                    let take = self.thinking_voice();
                    let take = self.performed(Event::Thinking, take);
                    self.start(take, 0.55 / (1. + 0.25 * loops as f32));
                }
            } else {
                break;
            }
        }
        out[i..].fill(0);

        let mut total_valid = i;
        let ov_rem = self.overlays[0]
            .remaining()
            .max(self.overlays[1].remaining())
            .min(out.len());
        if ov_rem > 0 {
            let mix_len = total_valid.max(ov_rem);
            self.overlays[0].mix_into(&mut out[..mix_len]);
            self.overlays[1].mix_into(&mut out[..mix_len]);
            total_valid = mix_len;
        }
        total_valid
    }

    fn fade_len(&self) -> u16 {
        (self.sample_rate() / 200) as u16
    }

    fn performed(&mut self, event: Event, built_in: Take) -> Take {
        let count = takes(self.character, event).count();
        if count == 0 {
            return built_in;
        }
        let mut index = ((self.rng.unit() * count as f32) as usize % count) as u16;
        if count > 1 && self.last_sung == Some((event, index)) {
            index = ((index as usize + 1) % count) as u16;
        }
        self.last_sung = Some((event, index));
        let intensity_q = match built_in {
            Take::Act(_, q, ..) => q,
            Take::Sung(_, _, q) => q,
        };
        Take::Sung(event, index, intensity_q)
    }

    fn thinking_voice(&mut self) -> Take {
        Take::from_intent(Intent {
            duration_ms: 850. + 240. * self.rng.signed(),
            ..Intent::new(Act::Working, 0.14)
        })
    }

    #[inline(never)]
    fn start(&mut self, take: Take, gain: f32) {
        let intensity = match take {
            Take::Act(_, q, ..) | Take::Sung(_, _, q) => q as f32 * (1.0 / 255.0),
        };
        let seed = self.rng.next_u32() | 2;
        let rate = self.sample_rate();
        let mut config = self.personality.config(intensity, rate, seed);
        if self.focus() {
            config.character *= 0.80;
        }
        let started = match take {
            Take::Act(act, eq, d_ms, r_hz) => {
                let intent = Intent {
                    act,
                    energy: eq as f32 * (1.0 / 255.0),
                    duration_ms: d_ms as f32,
                    register_hz: r_hz as f32,
                };
                let avoid = self
                    .last_variant
                    .and_then(|(a, v)| (a == intent.act).then_some(v));
                match self.engine.reset_intent_avoid(intent, config, avoid) {
                    Ok(v) => {
                        self.last_variant = Some((intent.act, v));
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            Take::Sung(event, index, _) => {
                config.pitch = (config.pitch * (1. + 0.03 * self.rng.signed())).clamp(0.5, 2.);
                config.speed = (config.speed * (1. + 0.04 * self.rng.signed())).clamp(0.5, 2.);
                let list = takes(self.character, event)
                    .nth(index as usize)
                    .unwrap_or("");
                self.engine.reset_keys(keys(list), config)
            }
        };
        debug_assert!(started.is_ok() && in_range(gain, 0., 1.));
        self.gain_q = (gain.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        if (self.flags & CFLAG_THINKING) != 0 {
            self.rest = (rate as f32 * (0.8 + 0.3 * self.rng.signed())).min(65535.0) as u16;
        }
    }
}

fn takes(character: &str, event: Event) -> impl Iterator<Item = &str> {
    character.lines().filter_map(move |line| {
        let (name, keys) = line.split_once(':')?;
        (name.trim() == event.name()).then_some(keys)
    })
}

fn keys(list: &str) -> impl Iterator<Item = Key> + '_ {
    list.split(',').map(|key| {
        let mut n = key
            .split_whitespace()
            .map(|v| v.parse::<f32>().unwrap_or(f32::NAN));
        let mut next = || n.next().unwrap_or(f32::NAN);
        let key = Key {
            ms: next(),
            hz: next(),
            pressure: next(),
        };
        if n.next().is_some() {
            Key {
                ms: f32::NAN,
                ..key
            }
        } else {
            key
        }
    })
}
