//! Run with `cargo run --example character`. Demonstrates the self-aware Poppy engine.
use r2d2_audio::{Creature, Event, Personality};

fn main() {
    let mut poppy = Creature::new(42, Personality::default(), 48_000).unwrap();
    let mut checksum = 0_i64;
    let mut block = [0_i16; 512];
    for (at_ms, event) in [
        (0, Event::Wake),
        (2_500, Event::Touched),
        (4_500, Event::Listening),
        (6_000, Event::Thinking),
        (8_500, Event::Reply),
        (10_500, Event::HeadShake),
        (15_000, Event::Idle),
        (20_000, Event::Sleep),
    ] {
        poppy.event(event, at_ms);
        let mut frames = 0;
        let limit = if event == Event::Thinking {
            48_000 * 2
        } else {
            48_000 * 4
        };
        while !poppy.is_finished() && frames < limit {
            let n = poppy.fill(&mut block);
            if n == 0 {
                break;
            }
            checksum += block[..n].iter().map(|&v| i64::from(v)).sum::<i64>();
            frames += n;
        }
        println!(
            "{:10} -> posture={:?} act={:?} ({frames} samples)",
            event.name(),
            poppy.mind().posture,
            poppy.mind().act
        );
    }
    println!("Source PCM checksum: {checksum}");
}
