//! Prints poses as JSON, one line for each time:
//! cargo run --example pose -- CHARACTER.json MOTION.json MS…

use piying::{Character, Motion, Pose, Puppet};
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [character, motion, times @ ..] = &args[..] else {
        return Err("expected CHARACTER.json MOTION.json MS…".into());
    };
    let character = Character::parse(&std::fs::read_to_string(character)?)?;
    let motion = Motion::parse(&std::fs::read_to_string(motion)?)?;
    let puppet = Puppet::new(character, motion)?;
    let mut pose = Pose::default();
    for time in times {
        let ms: f64 = time.parse()?;
        puppet.pose(ms, &mut pose);
        // Lists of numbers look the same in Rust and in JSON.
        let points = pose.points.as_flattened();
        println!(
            r#"{{"ms":{ms},"root":{:?},"points":{points:?},"order":{:?}}}"#,
            pose.root, pose.order
        );
    }
    Ok(())
}
