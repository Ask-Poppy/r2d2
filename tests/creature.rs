use r2d2_audio::{Act, Creature, Event, Mood, Personality, Posture};

const RATE: u32 = 48_000;

fn poppy() -> Creature {
    Creature::new(7, Personality::default(), RATE).unwrap()
}

fn drain(c: &mut Creature, block: usize, limit_s: f32) -> Vec<i16> {
    let mut out = Vec::new();
    let mut buf = vec![0; block];
    let limit = (limit_s * RATE as f32) as usize;
    while !c.is_finished() && out.len() < limit {
        let want = block.min(limit - out.len());
        let n = c.fill(&mut buf[..want]);
        out.extend_from_slice(&buf[..n]);
    }
    out
}

#[test]
fn the_same_event_never_repeats_twice_in_a_row() {
    let mut c = poppy();
    let mut previous = Vec::new();
    for i in 0..20 {
        c.event(Event::Listening, i * 10_000);
        let take = drain(&mut c, 512, 5.);
        assert!(take.iter().any(|&v| v != 0));
        assert_ne!(take, previous, "take {i} repeated");
        previous = take;
    }
}

#[test]
fn repeated_pokes_get_restraint_not_escalation() {
    let mut c = poppy();
    c.event(Event::Touched, 0);
    assert_eq!(c.mind().act, Some(Act::Acknowledge));
    drain(&mut c, 512, 1.);
    for i in 1..10 {
        c.event(Event::Touched, i * 500);
        assert_eq!(c.mind().act, None, "poke {i} should be quiet");
        assert!(drain(&mut c, 512, 1.).is_empty());
    }
    c.event(Event::Touched, 10_000);
    assert_eq!(c.mind().act, Some(Act::Acknowledge));
}

#[test]
fn thinking_holds_until_the_reply_then_switches_within_one_block() {
    let mut c = poppy();
    c.event(Event::Thinking, 0);
    assert_eq!(c.mind().posture, Posture::Thinking);
    let held = drain(&mut c, 512, 12.);
    assert_eq!(held.len(), 12 * RATE as usize);
    let energy = |s: &[i16]| s.iter().map(|&v| (v as f64).powi(2)).sum::<f64>();
    let second = RATE as usize;
    assert!(energy(&held[10 * second..]) > 0.);
    assert!(energy(&held[8 * second..12 * second]) < energy(&held[..4 * second]));
    c.event(Event::Reply, 12_000);
    assert_eq!(c.mind().posture, Posture::Awake);
    let mut block = [0i16; 512];
    assert_eq!(c.fill(&mut block), 512);
    assert!(block[300..].iter().any(|&v| v.unsigned_abs() > 50));
    let rest = drain(&mut c, 512, 2.);
    assert!(c.is_finished() && rest.len() < RATE as usize);
}

#[test]
fn idle_yawn_and_sleep_goodbye_are_context_aware() {
    let mut c = poppy();
    assert_eq!(c.mind().posture, Posture::Asleep);
    c.event(Event::Wake, 0);
    assert_eq!(c.mind().posture, Posture::Awake);
    let _ = drain(&mut c, 512, 3.);

    // Idle after sitting quiet triggers a soft yawn, then stays quiet if repeated soon.
    c.event(Event::Idle, 60_000);
    assert_eq!(c.mind().posture, Posture::Idle);
    assert_eq!(c.mind().act, Some(Act::Play(Mood::Yawn)));
    let yawn = drain(&mut c, 512, 4.);
    assert!(yawn.iter().any(|&v| v.unsigned_abs() > 500));

    c.event(Event::Idle, 70_000);
    assert_eq!(c.mind().act, None);

    // Turning itself off after being idle plays Goodbye and enters Asleep posture.
    c.event(Event::Sleep, 90_000);
    assert_eq!(c.mind().posture, Posture::Asleep);
    assert_eq!(c.mind().act, Some(Act::Goodbye));
    let bye = drain(&mut c, 512, 3.);
    assert!(bye.iter().any(|&v| v.unsigned_abs() > 500));
}

#[test]
fn physical_actions_and_tactile_cues_work_through_one_engine() {
    let mut c = poppy();
    c.event(Event::TouchClick, 0);
    let click = drain(&mut c, 512, 0.5);
    assert!(click.len() < RATE as usize / 10);
    assert!(click.iter().any(|&v| v.unsigned_abs() > 500));

    c.event(Event::HeadShake, 1_000);
    assert_eq!(c.mind().act, Some(Act::HeadShake));
    let shake = drain(&mut c, 512, 2.);
    assert!(shake.iter().any(|&v| v.unsigned_abs() > 1000));

    c.event(Event::Shaken, 4_000);
    assert_eq!(c.mind().act, Some(Act::Play(Mood::Shaken)));
    let shaken = drain(&mut c, 512, 3.);
    assert!(shaken.iter().any(|&v| v.unsigned_abs() > 1000));

    // Charging always uses Act::Charge—perkier when awake, softer when asleep.
    c.event(Event::Charging, 7_000);
    assert_eq!(c.mind().act, Some(Act::Charge));
    let awake_charge = drain(&mut c, 512, 2.);
    let rms =
        |s: &[i16]| (s.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt();

    c.event(Event::Sleep, 10_000);
    let _ = drain(&mut c, 512, 2.);
    c.event(Event::Charging, 13_000);
    assert_eq!(c.mind().act, Some(Act::Charge));
    let asleep_charge = drain(&mut c, 512, 2.);
    assert!(rms(&asleep_charge) < rms(&awake_charge));
}

#[test]
fn output_does_not_depend_on_buffer_size() {
    let render = |block| {
        let mut c = poppy();
        let mut out = Vec::new();
        for (event, at) in [
            (Event::Wake, 0),
            (Event::Touched, 3000),
            (Event::Thinking, 5000),
        ] {
            c.event(event, at);
            out.extend(drain(&mut c, block, 2.));
        }
        out
    };
    assert_eq!(render(64), render(512));
}

const HUMMED: &str = "# a test character\n\
touched: 0 300 0, 80 420 0.9, 260 380 0.6, 320 360 0\n\
touched: 0 260 0, 120 250 0.8, 300 200 0\n";

#[test]
fn a_character_file_replaces_only_the_events_it_names() {
    let mut plain = poppy();
    let mut hummed = Creature::with_character(7, Personality::default(), RATE, HUMMED).unwrap();
    plain.event(Event::Listening, 0);
    hummed.event(Event::Listening, 0);
    assert_eq!(drain(&mut plain, 512, 3.), drain(&mut hummed, 512, 3.));
    let mut previous = Vec::new();
    for i in 0..8 {
        hummed.event(Event::Touched, 10_000 + i * 10_000);
        assert_eq!(hummed.mind().act, None);
        let take = drain(&mut hummed, 512, 3.);
        assert!(take.len() < RATE as usize / 2 && take.iter().any(|&v| v != 0));
        assert_ne!(take, previous);
        previous = take;
    }
}

#[test]
fn a_bad_character_file_is_rejected_when_loaded() {
    for bad in [
        "dance: 0 300 0, 100 300 1",
        "touched: 0 300 0, 100 9999 1",
        "touched: 0 300 0, 100 300",
        "touched: 0 300 0 1, 100 300 1",
        "touched: 100 300 0, 50 300 1",
        "touched: 0 300 0, 100 300 0",
        "touched 0 300 0, 100 300 1",
    ] {
        assert!(
            Creature::with_character(1, Personality::default(), RATE, bad).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn the_embedded_character_file_loads() {
    Creature::with_character(1, Personality::default(), RATE, r2d2_audio::CHARACTER).unwrap();
}
