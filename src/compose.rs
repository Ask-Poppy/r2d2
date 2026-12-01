//! Repertoire-based vocal composition: each act has multiple universal phrasings
//! (tonations) stored as compact knots in flash. A seed chooses *which* phrasing
//! fits the moment (steered by energy) and performs it with varied pace, tune,
//! melodic span, rubato, and vocal openness—recognizable every time, never canned.
use crate::{Contour, Error, Knot, MAX_KNOTS, Random, in_range};

/// Named expressions kept for firmware compatibility and theatrical play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Awake,
    Yawn,
    Shaken,
    Ready,
    Curious,
    Happy,
    Sad,
    Alarm,
    Celebrate,
    Wrong,
    Waiting,
    Bored,
}

impl Mood {
    pub const ALL: [Self; 12] = [
        Self::Awake,
        Self::Yawn,
        Self::Shaken,
        Self::Ready,
        Self::Curious,
        Self::Happy,
        Self::Sad,
        Self::Alarm,
        Self::Celebrate,
        Self::Wrong,
        Self::Waiting,
        Self::Bored,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Awake => "awake",
            Self::Yawn => "yawn",
            Self::Shaken => "shaken",
            Self::Ready => "ready",
            Self::Curious => "curious",
            Self::Happy => "happy",
            Self::Sad => "sad",
            Self::Alarm => "alarm",
            Self::Celebrate => "celebrate",
            Self::Wrong => "wrong",
            Self::Waiting => "waiting",
            Self::Bored => "bored",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// What a sound communicates in Poppy's physical & conversational life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Hello,
    Acknowledge,
    /// "Go on": attentive, upward lift.
    Listening,
    /// Real activity in flight: contemplating, unobtrusive.
    Working,
    Curious,
    /// Warm upward resolution for understanding or success.
    GotIt,
    /// Something didn't work: honest, gentle fall.
    Oops,
    /// Requested timer or actionable event.
    Alert,
    /// Winding down / powering off after being idle ("goodnight").
    Goodbye,
    /// Physical head-shake reaction ("uh-uh" / brushing off).
    HeadShake,
    /// Plugged in to charge while awake: electric perk-up.
    Charge,
    /// Theatrical play or physical character sound (yawn, shaken, sad, bored).
    Play(Mood),
}

impl Act {
    pub const ALL: [(&'static str, Self); 11] = [
        ("hello", Self::Hello),
        ("acknowledge", Self::Acknowledge),
        ("listening", Self::Listening),
        ("working", Self::Working),
        ("curious", Self::Curious),
        ("got-it", Self::GotIt),
        ("oops", Self::Oops),
        ("alert", Self::Alert),
        ("goodbye", Self::Goodbye),
        ("head-shake", Self::HeadShake),
        ("charge", Self::Charge),
    ];

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(n, _)| *n == name)
            .map(|&(_, act)| act)
    }
}

/// What to communicate (`act`) and how lively the moment is (`energy`: 0..1).
#[derive(Clone, Copy, Debug)]
pub struct Intent {
    pub act: Act,
    /// 0 = calm, sleepy .. 1 = bright, lively.
    pub energy: f32,
    /// 200..3500 ms, or 0 for the phrasing's natural length.
    pub duration_ms: f32,
    /// Optional register override in Hz (75..1000), or 0 for energy-derived.
    pub register_hz: f32,
}

impl Intent {
    pub const fn new(act: Act, energy: f32) -> Self {
        Self {
            act,
            energy,
            duration_ms: 0.,
            register_hz: 0.,
        }
    }

    pub const fn for_mood(mood: Mood) -> Self {
        match mood {
            Mood::Awake => Self::new(Act::Hello, 0.50),
            Mood::Ready => Self::new(Act::Acknowledge, 0.50),
            Mood::Curious => Self::new(Act::Curious, 0.45),
            Mood::Happy => Self::new(Act::GotIt, 0.65),
            Mood::Celebrate => Self {
                duration_ms: 1350.,
                ..Self::new(Act::GotIt, 0.90)
            },
            Mood::Wrong => Self::new(Act::Oops, 0.40),
            Mood::Waiting => Self::new(Act::Working, 0.18),
            Mood::Alarm => Self::new(Act::Alert, 0.92),
            Mood::Yawn => Self::new(Act::Play(Mood::Yawn), 0.15),
            Mood::Shaken => Self::new(Act::Play(Mood::Shaken), 0.90),
            Mood::Sad => Self::new(Act::Play(Mood::Sad), 0.20),
            Mood::Bored => Self::new(Act::Play(Mood::Bored), 0.05),
        }
    }

    pub(crate) fn valid(self) -> bool {
        in_range(self.energy, 0., 1.)
            && (self.duration_ms == 0. || in_range(self.duration_ms, 200., 3500.))
            && (self.register_hz == 0. || in_range(self.register_hz, 75., 1000.))
    }
}

/// One point of a hummed / hand-performed contour (`poppy.character`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub ms: f32,
    pub hz: f32,
    pub pressure: f32,
}

struct Motif {
    knots: &'static [Knot],
    nominal_energy: f32,
    level: f32,
    vibrato_depth: f32,
    breath: f32,
    pulse_depth: f32,
    pulse_skew: f32,
    can_catch: bool,
}

const fn k(ms: f32, hz: f32, pressure: f32, openness: f32, pulse_hz: f32) -> Knot {
    Knot::new(ms, hz, pressure, openness, pulse_hz)
}

// ---------------------------------------------------------------------------
// Approved handmade character contours (in flash)
// ---------------------------------------------------------------------------

const YAWN: Motif = Motif {
    knots: &[
        k(0., 140., 0., 0.00, 8.0),
        k(70., 148., 0.70, 0.00, 8.2),
        k(270., 158., 0.96, 0.00, 8.6),
        k(420., 170., 0.40, 0.05, 8.8),
        k(650., 191., 0.48, 0.25, 9.0),
        k(1000., 250., 0.78, 0.35, 9.7),
        k(1200., 410., 1.00, 0.95, 13.5),
        k(1450., 447., 0.87, 0.95, 14.7),
        k(1800., 510., 0.23, 0.30, 16.0),
        k(1980., 535., 0.10, 0.25, 16.4),
        k(2220., 565., 0.98, 0.30, 16.6),
        k(2450., 560., 0.76, 0.25, 15.8),
        k(2750., 554., 0.17, 0.20, 15.5),
        k(3000., 510., 0., 0.20, 14.0),
    ],
    nominal_energy: 0.15,
    level: 1.0,
    vibrato_depth: 0.025,
    breath: 0.012,
    pulse_depth: 0.96,
    pulse_skew: 0.85,
    can_catch: true,
};

const SHAKEN: Motif = Motif {
    knots: &[
        k(0., 160., 0., 0.00, 13.),
        k(170., 230., 0.30, 0.05, 14.),
        k(270., 330., 0.85, 0.35, 16.),
        k(450., 490., 0.92, 0.35, 19.),
        k(650., 710., 0.75, 0.35, 22.),
        k(850., 540., 0.60, 0.25, 18.),
        k(920., 320., 0., 0.25, 15.),
        k(1460., 350., 0., 0.25, 12.),
        k(1510., 1000., 0.78, 0.95, 3.),
        k(1570., 580., 0.15, 0.30, 3.),
        k(1710., 300., 0.03, 0.25, 2.),
        k(2000., 180., 0., 0.25, 2.),
    ],
    nominal_energy: 0.90,
    level: 1.0,
    vibrato_depth: 0.018,
    breath: 0.012,
    pulse_depth: 0.88,
    pulse_skew: 0.40,
    can_catch: false,
};

const AWAKE: Motif = Motif {
    knots: &[
        k(0., 200., 0., 0.05, 10.2),
        k(410., 242., 0.96, 0.35, 13.2),
        k(790., 385., 0.20, 0.98, 18.4),
        k(1040., 392., 0.92, 0.84, 15.6),
        k(1260., 376., 0., 0.70, 13.0),
        k(1420., 460., 0., 0.05, 10.2),
        k(1540., 415., 0.68, 0.35, 13.2),
        k(1660., 360., 0.14, 0.95, 18.0),
        k(1740., 380., 0.65, 0.80, 15.0),
        k(1800., 372., 0., 0.70, 13.0),
    ],
    nominal_energy: 0.42,
    level: 0.95,
    vibrato_depth: 0.024,
    breath: 0.014,
    pulse_depth: 0.92,
    pulse_skew: 0.70,
    can_catch: true,
};

/// Brisk friendly "hi-ya!" two-syllable greeting when already lively.
const HELLO_BRIGHT: Motif = Motif {
    knots: &[
        k(0., 265., 0., 0.25, 10.),
        k(110., 350., 0.86, 0.55, 13.),
        k(240., 420., 0.68, 0.82, 11.),
        k(320., 400., 0., 0.65, 8.),
        k(400., 390., 0., 0.60, 7.),
        k(520., 480., 0.88, 0.92, 5.),
        k(690., 430., 0.42, 0.78, 4.),
        k(780., 395., 0., 0.55, 3.),
    ],
    nominal_energy: 0.68,
    level: 0.90,
    vibrato_depth: 0.020,
    breath: 0.012,
    pulse_depth: 0.74,
    pulse_skew: 0.58,
    can_catch: false,
};

const SAD: Motif = Motif {
    knots: &[
        k(0., 300., 0., 0.85, 8.1),
        k(105., 268., 0.95, 0.65, 9.9),
        k(310., 210., 0.42, 0.25, 6.0),
        k(540., 152., 0., 0.05, 3.0),
        k(700., 242., 0., 0.80, 8.0),
        k(840., 215., 0.72, 0.60, 9.5),
        k(1140., 168., 0.30, 0.20, 5.5),
        k(1500., 124., 0., 0.05, 3.0),
    ],
    nominal_energy: 0.20,
    level: 0.92,
    vibrato_depth: 0.026,
    breath: 0.018,
    pulse_depth: 0.76,
    pulse_skew: 0.76,
    can_catch: false,
};

const BORED: Motif = Motif {
    knots: &[
        k(0., 135., 0., 0.05, 7.3),
        k(580., 160., 0.95, 0.35, 10.3),
        k(1140., 250., 0.20, 0.96, 16.2),
        k(1500., 225., 0.90, 0.82, 13.6),
        k(1850., 196., 0., 0.70, 11.2),
    ],
    nominal_energy: 0.05,
    level: 0.92,
    vibrato_depth: 0.028,
    breath: 0.019,
    pulse_depth: 0.94,
    pulse_skew: 0.80,
    can_catch: true,
};

// ---------------------------------------------------------------------------
// Acknowledge ("mm-hmm!", "yep!", "uh-huh!")
// ---------------------------------------------------------------------------

const ACK_MMHMM: Motif = Motif {
    knots: &[
        k(0., 210., 0., 0.12, 8.),
        k(85., 235., 0.72, 0.25, 11.),
        k(175., 215., 0.35, 0.25, 10.),
        k(290., 335., 0.92, 0.78, 13.),
        k(410., 365., 0.55, 0.85, 8.),
        k(470., 350., 0., 0.65, 6.),
    ],
    nominal_energy: 0.50,
    level: 0.88,
    vibrato_depth: 0.020,
    breath: 0.012,
    pulse_depth: 0.78,
    pulse_skew: 0.60,
    can_catch: false,
};

const ACK_NOD: Motif = Motif {
    knots: &[
        k(0., 240., 0., 0.20, 8.),
        k(95., 310., 0.84, 0.55, 10.),
        k(230., 340., 0.60, 0.75, 8.),
        k(330., 315., 0., 0.45, 5.),
    ],
    nominal_energy: 0.32,
    level: 0.84,
    vibrato_depth: 0.018,
    breath: 0.012,
    pulse_depth: 0.68,
    pulse_skew: 0.62,
    can_catch: false,
};

const ACK_CHIRP: Motif = Motif {
    knots: &[
        k(0., 280., 0., 0.35, 11.),
        k(75., 360., 0.82, 0.68, 14.),
        k(150., 330., 0., 0.50, 9.),
        k(210., 365., 0., 0.60, 8.),
        k(295., 455., 0.88, 0.92, 5.),
        k(395., 430., 0., 0.78, 4.),
    ],
    nominal_energy: 0.76,
    level: 0.88,
    vibrato_depth: 0.018,
    breath: 0.010,
    pulse_depth: 0.68,
    pulse_skew: 0.55,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// Listening ("hm?", "oh?")
// ---------------------------------------------------------------------------

const LISTEN_LIFT: Motif = Motif {
    knots: &[
        k(0., 245., 0., 0.18, 8.),
        k(110., 260., 0.70, 0.32, 10.),
        k(250., 305., 0.86, 0.62, 11.),
        k(390., 390., 0.78, 0.94, 5.),
        k(480., 425., 0., 0.95, 3.),
    ],
    nominal_energy: 0.45,
    level: 0.86,
    vibrato_depth: 0.020,
    breath: 0.012,
    pulse_depth: 0.72,
    pulse_skew: 0.60,
    can_catch: false,
};

const LISTEN_DIP_RISE: Motif = Motif {
    knots: &[
        k(0., 265., 0., 0.20, 8.),
        k(115., 235., 0.64, 0.25, 9.),
        k(270., 325., 0.84, 0.68, 10.),
        k(420., 415., 0.72, 0.94, 4.),
        k(510., 445., 0., 0.92, 3.),
    ],
    nominal_energy: 0.60,
    level: 0.86,
    vibrato_depth: 0.020,
    breath: 0.012,
    pulse_depth: 0.70,
    pulse_skew: 0.58,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// Thinking / Working ("HMMMmm…", "hm-hmm…", "hmm?…", "mrrr-mm…")
// ---------------------------------------------------------------------------

const THINK_HMM: Motif = Motif {
    knots: &[
        k(0., 235., 0., 0.12, 8.0),
        k(110., 260., 0.78, 0.28, 9.5),
        k(380., 245., 0.68, 0.22, 9.0),
        k(720., 220., 0.46, 0.14, 7.5),
        k(980., 202., 0., 0.08, 6.0),
    ],
    nominal_energy: 0.16,
    level: 0.72,
    vibrato_depth: 0.020,
    breath: 0.016,
    pulse_depth: 0.68,
    pulse_skew: 0.75,
    can_catch: true,
};

const THINK_DOUBLE: Motif = Motif {
    knots: &[
        k(0., 210., 0., 0.10, 8.0),
        k(85., 232., 0.62, 0.24, 10.0),
        k(180., 218., 0., 0.14, 8.0),
        k(260., 225., 0., 0.14, 8.0),
        k(400., 258., 0.74, 0.30, 9.5),
        k(740., 236., 0.52, 0.18, 8.0),
        k(980., 212., 0., 0.08, 6.0),
    ],
    nominal_energy: 0.22,
    level: 0.72,
    vibrato_depth: 0.018,
    breath: 0.015,
    pulse_depth: 0.65,
    pulse_skew: 0.72,
    can_catch: false,
};

const THINK_WONDER: Motif = Motif {
    knots: &[
        k(0., 215., 0., 0.15, 7.5),
        k(160., 225., 0.68, 0.28, 9.0),
        k(460., 272., 0.72, 0.48, 10.5),
        k(760., 262., 0.44, 0.36, 8.5),
        k(960., 248., 0., 0.22, 6.5),
    ],
    nominal_energy: 0.28,
    level: 0.70,
    vibrato_depth: 0.020,
    breath: 0.014,
    pulse_depth: 0.62,
    pulse_skew: 0.68,
    can_catch: false,
};

const THINK_PURR: Motif = Motif {
    knots: &[
        k(0., 168., 0., 0.06, 11.0),
        k(180., 196., 0.76, 0.22, 13.5),
        k(520., 188., 0.64, 0.18, 12.5),
        k(840., 172., 0.38, 0.10, 10.0),
        k(1080., 160., 0., 0.04, 8.0),
    ],
    nominal_energy: 0.10,
    level: 0.76,
    vibrato_depth: 0.024,
    breath: 0.018,
    pulse_depth: 0.88,
    pulse_skew: 0.80,
    can_catch: true,
};

// ---------------------------------------------------------------------------
// Curious ("hmm… oh?", "huh?!")
// ---------------------------------------------------------------------------

const CURIOUS_TWO: Motif = Motif {
    knots: &[
        k(0., 235., 0., 0.12, 8.),
        k(180., 215., 0.66, 0.25, 10.),
        k(380., 270., 0.76, 0.45, 12.),
        k(490., 290., 0., 0.40, 9.),
        k(590., 325., 0., 0.60, 6.),
        k(760., 450., 0.86, 0.92, 4.),
        k(950., 575., 0.78, 0.98, 3.),
        k(1080., 610., 0., 0.96, 2.),
    ],
    nominal_energy: 0.42,
    level: 0.88,
    vibrato_depth: 0.022,
    breath: 0.012,
    pulse_depth: 0.80,
    pulse_skew: 0.60,
    can_catch: false,
};

const CURIOUS_QUICK: Motif = Motif {
    knots: &[
        k(0., 265., 0., 0.22, 9.),
        k(120., 245., 0.74, 0.35, 11.),
        k(300., 385., 0.88, 0.82, 8.),
        k(500., 565., 0.82, 0.98, 4.),
        k(640., 605., 0., 0.95, 2.),
    ],
    nominal_energy: 0.65,
    level: 0.88,
    vibrato_depth: 0.020,
    breath: 0.012,
    pulse_depth: 0.72,
    pulse_skew: 0.56,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// GotIt ("ta-da!", "aha!")
// ---------------------------------------------------------------------------

const GOTIT_TRIAD: Motif = Motif {
    knots: &[
        k(0., 285., 0., 0.20, 10.),
        k(130., 330., 0.84, 0.45, 14.),
        k(260., 415., 0.78, 0.72, 12.),
        k(350., 415., 0., 0.65, 8.),
        k(430., 440., 0., 0.78, 5.),
        k(560., 555., 0.94, 0.96, 3.),
        k(740., 660., 0.88, 0.98, 2.),
        k(920., 675., 0., 0.92, 2.),
    ],
    nominal_energy: 0.75,
    level: 0.94,
    vibrato_depth: 0.020,
    breath: 0.010,
    pulse_depth: 0.74,
    pulse_skew: 0.55,
    can_catch: false,
};

const GOTIT_AHA: Motif = Motif {
    knots: &[
        k(0., 300., 0., 0.28, 10.),
        k(110., 340., 0.78, 0.52, 12.),
        k(210., 325., 0., 0.45, 9.),
        k(280., 390., 0., 0.70, 6.),
        k(410., 575., 0.92, 0.96, 3.),
        k(590., 610., 0.62, 0.94, 2.),
        k(700., 580., 0., 0.80, 2.),
    ],
    nominal_energy: 0.55,
    level: 0.90,
    vibrato_depth: 0.018,
    breath: 0.010,
    pulse_depth: 0.70,
    pulse_skew: 0.55,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// Oops ("uh-oh", soft "aww…")
// ---------------------------------------------------------------------------

const OOPS_UHOH: Motif = Motif {
    knots: &[
        k(0., 365., 0., 0.35, 11.),
        k(80., 398., 0.86, 0.45, 13.),
        k(175., 365., 0.48, 0.35, 11.),
        k(220., 342., 0., 0.28, 9.),
        k(280., 296., 0., 0.25, 9.),
        k(365., 282., 0.80, 0.22, 10.),
        k(485., 235., 0.42, 0.14, 8.),
        k(555., 218., 0., 0.08, 7.),
    ],
    nominal_energy: 0.42,
    level: 0.86,
    vibrato_depth: 0.020,
    breath: 0.013,
    pulse_depth: 0.72,
    pulse_skew: 0.60,
    can_catch: false,
};

const OOPS_SIGH: Motif = Motif {
    knots: &[
        k(0., 340., 0., 0.32, 10.),
        k(100., 355., 0.78, 0.42, 11.),
        k(285., 265., 0.56, 0.24, 9.),
        k(455., 205., 0.28, 0.12, 7.5),
        k(540., 185., 0., 0.06, 6.5),
    ],
    nominal_energy: 0.28,
    level: 0.84,
    vibrato_depth: 0.020,
    breath: 0.014,
    pulse_depth: 0.70,
    pulse_skew: 0.65,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// Alert
// ---------------------------------------------------------------------------

const ALERT: Motif = Motif {
    knots: &[
        k(0., 480., 0., 0.35, 16.),
        k(180., 660., 0.95, 0.55, 22.),
        k(360., 510., 0.35, 0.35, 18.),
        k(560., 540., 0.82, 0.40, 20.),
        k(720., 440., 0., 0.30, 14.),
        k(900., 540., 0., 0.70, 6.),
        k(1040., 760., 0.96, 0.96, 4.),
        k(1260., 660., 0.60, 0.92, 4.),
        k(1400., 560., 0., 0.80, 3.),
    ],
    nominal_energy: 0.92,
    level: 0.96,
    vibrato_depth: 0.018,
    breath: 0.010,
    pulse_depth: 0.86,
    pulse_skew: 0.45,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// Goodbye / Goodnight ("good-night~", "night-night~", lullaby triad, yawn-off, quick "bye~")
// ---------------------------------------------------------------------------

const NIGHT_GOODNIGHT: Motif = Motif {
    knots: &[
        k(0., 342., 0., 0.42, 9.5),
        k(105., 388., 0.84, 0.66, 10.5),
        k(245., 370., 0.60, 0.56, 9.5),
        k(315., 348., 0., 0.42, 8.5),
        k(385., 328., 0., 0.42, 8.5),
        k(495., 322., 0.78, 0.50, 8.0),
        k(670., 295., 0.48, 0.30, 7.0),
        k(810., 270., 0., 0.16, 6.0),
    ],
    nominal_energy: 0.42,
    level: 0.84,
    vibrato_depth: 0.020,
    breath: 0.015,
    pulse_depth: 0.68,
    pulse_skew: 0.70,
    can_catch: false,
};

const NIGHT_COZY: Motif = Motif {
    knots: &[
        k(0., 272., 0., 0.22, 8.0),
        k(130., 300., 0.74, 0.38, 8.8),
        k(305., 276., 0.48, 0.28, 8.0),
        k(390., 254., 0., 0.20, 7.0),
        k(475., 242., 0., 0.20, 7.0),
        k(610., 234., 0.66, 0.26, 6.8),
        k(805., 208., 0.36, 0.14, 6.0),
        k(960., 190., 0., 0.08, 5.5),
    ],
    nominal_energy: 0.16,
    level: 0.80,
    vibrato_depth: 0.022,
    breath: 0.018,
    pulse_depth: 0.74,
    pulse_skew: 0.74,
    can_catch: false,
};

const NIGHT_LULLABY: Motif = Motif {
    knots: &[
        k(0., 430., 0., 0.65, 5.5),
        k(95., 445., 0.78, 0.88, 5.5),
        k(235., 435., 0., 0.75, 5.0),
        k(285., 355., 0., 0.62, 5.0),
        k(385., 352., 0.74, 0.78, 5.0),
        k(525., 342., 0., 0.62, 4.8),
        k(580., 295., 0., 0.48, 4.8),
        k(700., 292., 0.70, 0.56, 4.5),
        k(910., 280., 0., 0.28, 4.0),
    ],
    nominal_energy: 0.52,
    level: 0.84,
    vibrato_depth: 0.016,
    breath: 0.010,
    pulse_depth: 0.40,
    pulse_skew: 0.62,
    can_catch: false,
};

const NIGHT_YAWN_OFF: Motif = Motif {
    knots: &[
        k(0., 198., 0., 0.06, 8.5),
        k(150., 240., 0.78, 0.28, 10.0),
        k(360., 318., 0.86, 0.68, 12.0),
        k(555., 285., 0.46, 0.36, 10.0),
        k(765., 225., 0.62, 0.22, 8.5),
        k(960., 174., 0.30, 0.12, 7.0),
        k(1090., 152., 0., 0.06, 6.0),
    ],
    nominal_energy: 0.12,
    level: 0.82,
    vibrato_depth: 0.022,
    breath: 0.016,
    pulse_depth: 0.82,
    pulse_skew: 0.76,
    can_catch: false,
};

const NIGHT_QUICK: Motif = Motif {
    knots: &[
        k(0., 328., 0., 0.38, 8.5),
        k(110., 350., 0.80, 0.60, 9.5),
        k(330., 282., 0.52, 0.36, 8.0),
        k(515., 245., 0., 0.18, 6.5),
    ],
    nominal_energy: 0.34,
    level: 0.82,
    vibrato_depth: 0.018,
    breath: 0.014,
    pulse_depth: 0.62,
    pulse_skew: 0.68,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// HeadShake ("uh-uh", "no-no-no", quick head-rattle)
// ---------------------------------------------------------------------------

const SHAKE_UHUH: Motif = Motif {
    knots: &[
        k(0., 315., 0., 0.25, 15.),
        k(70., 350., 0.88, 0.42, 19.),
        k(145., 310., 0.42, 0.30, 15.),
        k(190., 290., 0., 0.22, 12.),
        k(250., 270., 0., 0.22, 12.),
        k(330., 258., 0.84, 0.30, 16.),
        k(440., 225., 0.40, 0.18, 11.),
        k(520., 205., 0., 0.10, 7.),
    ],
    nominal_energy: 0.50,
    level: 0.88,
    vibrato_depth: 0.020,
    breath: 0.014,
    pulse_depth: 0.82,
    pulse_skew: 0.50,
    can_catch: false,
};

const SHAKE_PLAYFUL: Motif = Motif {
    knots: &[
        k(0., 350., 0., 0.30, 16.),
        k(65., 395., 0.86, 0.50, 20.),
        k(140., 340., 0., 0.30, 14.),
        k(190., 305., 0., 0.28, 14.),
        k(265., 330., 0.84, 0.42, 18.),
        k(340., 280., 0., 0.25, 13.),
        k(395., 255., 0., 0.22, 12.),
        k(485., 255., 0.78, 0.26, 15.),
        k(630., 210., 0., 0.12, 8.),
    ],
    nominal_energy: 0.65,
    level: 0.88,
    vibrato_depth: 0.020,
    breath: 0.014,
    pulse_depth: 0.80,
    pulse_skew: 0.50,
    can_catch: false,
};

const SHAKE_RATTLE: Motif = Motif {
    knots: &[
        k(0., 290., 0., 0.22, 18.),
        k(65., 415., 0.88, 0.45, 24.),
        k(130., 265., 0.55, 0.22, 20.),
        k(205., 425., 0.90, 0.48, 25.),
        k(275., 255., 0.48, 0.20, 18.),
        k(345., 365., 0.70, 0.35, 20.),
        k(460., 230., 0., 0.12, 10.),
    ],
    nominal_energy: 0.78,
    level: 0.90,
    vibrato_depth: 0.022,
    breath: 0.015,
    pulse_depth: 0.88,
    pulse_skew: 0.42,
    can_catch: false,
};

// ---------------------------------------------------------------------------
// Charge (warm relieved "ooh—ahh, nice!" emotional perk when plugged in)
// ---------------------------------------------------------------------------

const CHARGE_PERK: Motif = Motif {
    knots: &[
        k(0., 210., 0., 0.14, 9.0),
        k(120., 305., 0.80, 0.42, 12.5),
        k(265., 425., 0.86, 0.72, 13.5),
        k(375., 395., 0.24, 0.55, 11.0),
        k(505., 515., 0.88, 0.92, 8.5),
        k(670., 455., 0.58, 0.78, 7.5),
        k(810., 385., 0., 0.42, 6.0),
    ],
    nominal_energy: 0.65,
    level: 0.88,
    vibrato_depth: 0.024,
    breath: 0.015,
    pulse_depth: 0.76,
    pulse_skew: 0.70,
    can_catch: false,
};

const CHARGE_PURR: Motif = Motif {
    knots: &[
        k(0., 195., 0., 0.10, 8.5),
        k(155., 265., 0.78, 0.34, 11.0),
        k(350., 395., 0.84, 0.74, 11.5),
        k(530., 430., 0.56, 0.84, 8.0),
        k(685., 355., 0., 0.38, 6.5),
    ],
    nominal_energy: 0.35,
    level: 0.85,
    vibrato_depth: 0.024,
    breath: 0.016,
    pulse_depth: 0.78,
    pulse_skew: 0.74,
    can_catch: true,
};

/// Repertoire of phrasings (tonations) for each act. Index 0 is the canonical seed-1 take.
fn repertoire(act: Act) -> &'static [&'static Motif] {
    match act {
        Act::Hello => &[&AWAKE, &HELLO_BRIGHT],
        Act::Acknowledge => &[&ACK_MMHMM, &ACK_NOD, &ACK_CHIRP],
        Act::Listening => &[&LISTEN_LIFT, &LISTEN_DIP_RISE],
        Act::Working => &[&THINK_HMM, &THINK_DOUBLE, &THINK_WONDER, &THINK_PURR],
        Act::Curious => &[&CURIOUS_TWO, &CURIOUS_QUICK],
        Act::GotIt => &[&GOTIT_TRIAD, &GOTIT_AHA],
        Act::Oops => &[&OOPS_UHOH, &OOPS_SIGH],
        Act::Alert => &[&ALERT],
        Act::Goodbye => &[
            &NIGHT_GOODNIGHT,
            &NIGHT_COZY,
            &NIGHT_LULLABY,
            &NIGHT_YAWN_OFF,
            &NIGHT_QUICK,
        ],
        Act::HeadShake => &[&SHAKE_UHUH, &SHAKE_PLAYFUL, &SHAKE_RATTLE],
        Act::Charge => &[&CHARGE_PERK, &CHARGE_PURR],
        Act::Play(Mood::Yawn) => &[&YAWN],
        Act::Play(Mood::Shaken) => &[&SHAKEN],
        Act::Play(Mood::Sad) => &[&SAD],
        Act::Play(Mood::Bored) => &[&BORED],
        Act::Play(m) => repertoire(Intent::for_mood(m).act),
    }
}

pub(crate) fn mood_into(mood: Mood, seed: u32, out: &mut Contour) {
    let _ = intent_into(Intent::for_mood(mood), seed, out);
}

/// Choose a phrasing from the act's repertoire (steered by energy + seed),
/// optionally avoiding `avoid` so consecutive triggers never repeat the same phrasing.
pub(crate) fn intent_into_avoid(
    intent: Intent,
    seed: u32,
    avoid: Option<u8>,
    out: &mut Contour,
) -> Result<u8, Error> {
    if !intent.valid() {
        return Err(Error::InvalidParameter);
    }
    let choices = repertoire(intent.act);
    let mut rng = Random::new(seed ^ 0x2545_f491);
    let vary = if seed == 1 { 0. } else { 1. };

    let chosen = if seed == 1 || choices.len() == 1 {
        0usize
    } else {
        // Steer by energy closeness, with enough randomness so seeds genuinely roam the repertoire.
        let mut best = (f32::MAX, 0usize);
        for (i, m) in choices.iter().enumerate() {
            if choices.len() > 1 && avoid == Some(i as u8) {
                continue;
            }
            let dist = (m.nominal_energy - intent.energy).abs();
            let score = dist * 0.55 + rng.unit();
            if score < best.0 {
                best = (score, i);
            }
        }
        best.1
    };
    let motif = choices[chosen];

    // Energy shifts register, openness, pulse speed, and tempo around the phrasing's nominal energy.
    let de = intent.energy - motif.nominal_energy;
    let energy_pitch = (1.0 + 0.50 * de).clamp(0.70, 1.50);
    let energy_tempo = (1.0 + 0.20 * de).clamp(0.78, 1.32);
    let energy_open = 0.22 * de;

    // Performance variation: pace, tune, melodic span, rubato, and openness.
    let register = energy_pitch * (1.0 + vary * 0.16 * rng.signed());
    let span = (1.0 + vary * 0.34 * rng.signed()).clamp(0.66, 1.44);
    let linger = vary * 0.24 * rng.signed();
    let tempo = (1.0 / energy_tempo) * (1.0 + vary * 0.22 * rng.signed());
    let ending = 1.0 + vary * 0.12 * rng.signed();
    let open_shift = vary * 0.20 * rng.signed();
    let pulse_mul = energy_tempo * (1.0 + vary * 0.20 * rng.signed());

    let src = motif.knots;
    let n = src.len();
    let total_ms = src[n - 1].ms;
    let root_hz = src[0].hz;

    let mut reg_scale = register;
    if intent.register_hz > 0. {
        let mid_hz = src[n / 2].hz;
        reg_scale = (intent.register_hz / mid_hz) * (1.0 + vary * 0.10 * rng.signed());
    }

    let time_scale = if intent.duration_ms > 0. {
        intent.duration_ms / total_ms
    } else {
        tempo
    };

    out.clear();
    out.level = motif.level;
    out.vibrato_hz = (5.6 + 1.4 * intent.energy + vary * 1.3 * rng.signed()).clamp(3.0, 11.0);
    out.vibrato_depth =
        (motif.vibrato_depth * (1.0 + vary * 0.30 * rng.signed())).clamp(0.008, 0.05);
    out.breath = (motif.breath * (1.0 + vary * 0.30 * rng.signed())).clamp(0.005, 0.04);
    out.pulse_depth = (motif.pulse_depth * (1.0 - vary * 0.16 * rng.unit())).clamp(0.25, 1.0);
    out.pulse_skew = (motif.pulse_skew + vary * 0.14 * rng.signed()).clamp(0.2, 0.95);

    let mut ms_acc = 0.0f32;
    let mut prev_warped = 0.0f32;
    for (i, &pt) in src.iter().enumerate() {
        let u = pt.ms / total_ms;
        let warped_u = u + linger * u * (1.0 - u);
        let mut dt = (warped_u - prev_warped) * total_ms * time_scale;
        prev_warped = warped_u;
        if i > 0 {
            let silent = src[i - 1].pressure == 0. && pt.pressure == 0.;
            if silent && vary > 0. && intent.duration_ms == 0. {
                dt *= 1.0 + 0.40 * rng.signed();
            }
            ms_acc += dt.max(8.0);
        }
        let ratio = pt.hz / root_hz;
        let shaped = 1.0 + span * (ratio - 1.0);
        let micro = 1.0 + vary * 0.05 * rng.signed();
        let end_mul = if i + 1 == n { ending } else { 1.0 };
        let hz = (root_hz * reg_scale * shaped.max(0.35) * micro * end_mul).clamp(80., 2200.);
        let pressure = if pt.pressure == 0. {
            0.
        } else {
            (pt.pressure * (1.0 - vary * 0.12 * rng.unit())).clamp(0.02, 1.0)
        };
        let openness =
            (pt.openness + energy_open + open_shift + vary * 0.07 * rng.signed()).clamp(0., 1.);
        let pulse_hz =
            (pt.pulse_hz * pulse_mul * (1.0 + vary * 0.12 * rng.signed())).clamp(0., 38.);
        out.push(Knot::new(ms_acc, hz, pressure, openness, pulse_hz))?;
    }

    if intent.duration_ms > 0. && out.len >= 2 {
        let len = out.len as usize;
        let actual = out.knots[len - 1].ms;
        if actual > 1. {
            let fix = intent.duration_ms / actual;
            for k in &mut out.knots[..len] {
                k.ms *= fix;
            }
        }
    }

    if vary > 0. {
        ornament(out, motif.can_catch, &mut rng);
    }
    Ok(chosen as u8)
}

pub(crate) fn intent_into(intent: Intent, seed: u32, out: &mut Contour) -> Result<(), Error> {
    intent_into_avoid(intent, seed, None, out).map(|_| ())
}

fn ornament(out: &mut Contour, can_catch: bool, rng: &mut Random) {
    let len = out.len as usize;
    if can_catch && len + 2 <= MAX_KNOTS && rng.signed() > 0.10 {
        let mut best = None;
        for i in 1..len.saturating_sub(2) {
            let (a, b) = (out.knots[i], out.knots[i + 1]);
            if a.pressure > 0.50 && b.pressure > 0.40 && (b.ms - a.ms) > 100. {
                best = Some(i);
                if rng.signed() > 0. {
                    break;
                }
            }
        }
        if let Some(i) = best {
            let (a, b) = (out.knots[i], out.knots[i + 1]);
            let lerp = |t: f32, pressure: f32| {
                Knot::new(
                    a.ms + t * (b.ms - a.ms),
                    a.hz + t * (b.hz - a.hz),
                    pressure,
                    a.openness + t * (b.openness - a.openness),
                    a.pulse_hz + t * (b.pulse_hz - a.pulse_hz),
                )
            };
            out.knots.copy_within(i + 1..len, i + 3);
            out.knots[i + 1] = lerp(0.38, 0.20 * a.pressure.min(b.pressure));
            out.knots[i + 2] = lerp(0.70, 0.94 * a.pressure.max(b.pressure));
            out.len += 2;
        }
    }
}

/// Stream hummed `Key { ms, hz, pressure }` points into a `Contour` (seed 1 = exact).
pub(crate) fn keys_into(
    keys: impl IntoIterator<Item = Key>,
    out: &mut Contour,
) -> Result<(), Error> {
    keys_into_varied(keys, 1, out)
}

/// Stream hummed `Key` points with musical performance variation when `seed != 1`.
pub(crate) fn keys_into_varied(
    keys: impl IntoIterator<Item = Key>,
    seed: u32,
    out: &mut Contour,
) -> Result<(), Error> {
    out.clear();
    out.level = 1.0;
    out.vibrato_hz = 6.0;
    out.vibrato_depth = 0.022;
    out.breath = 0.012;
    out.pulse_depth = 0.55;
    out.pulse_skew = 0.60;

    let mut prev: Option<Key> = None;
    let mut origin_ms: Option<f32> = None;
    let mut any_sound = false;

    for b in keys {
        let valid = in_range(b.ms, 0., 60_000.)
            && in_range(b.hz, 85., 1800.)
            && in_range(b.pressure, 0., 1.)
            && prev.is_none_or(|a| b.ms > a.ms);
        if !valid {
            return Err(Error::InvalidParameter);
        }
        if let Some(a) = prev {
            if origin_ms.is_none() && a.pressure == 0. && b.pressure == 0. {
                prev = Some(b);
                continue;
            }
            if origin_ms.is_none() {
                origin_ms = Some(a.ms);
                out.push(key_to_knot(a, a.ms))?;
            }
            if b.pressure > 0. || a.pressure > 0. {
                any_sound = true;
            }
            out.push(key_to_knot(b, origin_ms.unwrap()))?;
        }
        prev = Some(b);
    }

    if !any_sound || out.len < 2 {
        return Err(Error::InvalidParameter);
    }

    if seed != 1 {
        let len = out.len as usize;
        let mut rng = Random::new(seed ^ 0x9e37_79b9);
        let total = out.knots[len - 1].ms.max(1.);
        let root = out.knots[0].hz;
        let register = 1.0 + 0.16 * rng.signed();
        let span = (1.0 + 0.32 * rng.signed()).clamp(0.70, 1.40);
        let linger = 0.22 * rng.signed();
        let tempo = 1.0 + 0.20 * rng.signed();
        let open_shift = 0.20 * rng.signed();
        let pulse_mul = 1.0 + 0.20 * rng.signed();
        out.vibrato_hz = (6.0 + 1.2 * rng.signed()).clamp(3.5, 10.0);
        out.pulse_depth = (0.55 + 0.22 * rng.signed()).clamp(0.25, 0.90);

        let mut prev_ms = 0.0f32;
        for i in 0..len {
            let k = &mut out.knots[i];
            let u = k.ms / total;
            let warped = (u + linger * u * (1.0 - u)) * total * tempo;
            k.ms = if i == 0 {
                0.
            } else {
                warped.max(prev_ms + 8.0)
            };
            prev_ms = k.ms;
            let shaped = 1.0 + span * (k.hz / root - 1.0);
            k.hz = (root * register * shaped.max(0.40) * (1.0 + 0.05 * rng.signed()))
                .clamp(80., 2200.);
            if k.pressure > 0. {
                k.pressure = (k.pressure * (1.0 - 0.12 * rng.unit())).clamp(0.04, 1.0);
            }
            k.openness = (k.openness + open_shift + 0.06 * rng.signed()).clamp(0., 1.);
            k.pulse_hz = (k.pulse_hz * pulse_mul).clamp(0., 36.);
        }
        ornament(out, true, &mut rng);
    }
    Ok(())
}

fn key_to_knot(key: Key, origin_ms: f32) -> Knot {
    Knot::new(
        key.ms - origin_ms,
        key.hz,
        key.pressure,
        0.25 + 0.75 * key.pressure,
        8.0 + 12.0 * key.pressure,
    )
}
