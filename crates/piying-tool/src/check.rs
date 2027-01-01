//! Looks at the feet of a finished motion, as the player would show them.

use std::fmt::Write;

use piying::{Pose, Puppet};

use crate::legs::{self, Leg, Pair, SIDES};
use crate::{Failure, round};

/// About how many ms lie between two samples.
const EVERY: f64 = 8.0;
/// In lengths of the leg: a foot so far off the ground still stands on it.
const GROUND: f64 = 0.005;
/// How far a standing foot may slide.
const SLIDE: f64 = 0.02;

/// How the character is at one time.
pub struct Sample {
    pub ms: f64,
    /// The near foot and the far one.
    pub feet: [Foot; 2],
    /// The middle between the hips, along the ground, without the way it has gone.
    pub hip: f64,
}

pub struct Foot {
    /// Heel, ball and tip with the way the character has gone.
    sole: [Pair; 3],
    /// That of the lowest of them above the ground.
    pub height: f64,
    /// Where the lowest one is.
    x: f64,
    /// Both ends, without the way the character has gone.
    pub ends: [f64; 2],
    pub stands: bool,
}

/// One round, from its start.
pub fn samples(puppet: &Puppet, legs: &[Leg; 2]) -> Vec<Sample> {
    let length = puppet.motion().ms();
    let near = legs::size(legs) * GROUND;
    let count = (length / EVERY).ceil();
    let mut pose = Pose::default();
    let times = (0..count as usize).map(|i| round(i as f64 * length / count, 3));
    times
        .map(|ms| {
            puppet.pose(ms, &mut pose);
            let joint = |bone: usize| pose.joints[bone].map(f64::from);
            let feet =
                legs.each_ref().map(|leg| {
                    let sole = leg.sole.map(joint);
                    let [left, _, right, _] = legs::bounds(sole);
                    let sole = sole.map(|[x, y]| [x + pose.root[0], y + pose.root[1]]);
                    let [heel, ball, tip] = sole;
                    let lowest = [ball, tip].into_iter().fold(heel, |low, point| {
                        if point[1] > low[1] { point } else { low }
                    });
                    Foot {
                        sole,
                        height: -lowest[1],
                        x: lowest[0],
                        ends: [left, right],
                        stands: -lowest[1] <= near,
                    }
                });
            let [a, b] = legs.each_ref().map(|leg| joint(leg.thigh)[0]);
            Sample {
                ms,
                feet,
                hip: (a + b) / 2.0,
            }
        })
        .collect()
}

/// A line of JSON for each sample.
pub fn lines(samples: &[Sample]) -> String {
    let mut out = String::new();
    for Sample { ms, feet, .. } in samples {
        let [near, far] = feet.each_ref().map(|foot| {
            let [height, x] = [foot.height, foot.x].map(|v| round(v, 2));
            format!(r#"{{"height":{height},"x":{x},"ground":{}}}"#, foot.stands)
        });
        // Writing into a String does not fail.
        let _ = writeln!(out, r#"{{"ms":{ms},"near":{near},"far":{far}}}"#);
    }
    out
}

/// Fails with everything that is wrong with the feet, a line each.
pub fn problems(puppet: &Puppet, legs: &[Leg; 2], samples: &[Sample]) -> Result<(), Failure> {
    let leg = legs::size(legs);
    let (near, allowed) = (leg * GROUND, leg * SLIDE);
    let travel = puppet.motion().travel()[0] * puppet.character().unit();
    let mut found = Vec::new();
    for (i, side) in SIDES.iter().enumerate() {
        let mut problem = |ms: f64, what: String| {
            found.push(format!("{side} foot at {ms} ms: {what}"));
        };
        let heights = || samples.iter().map(|s| (s.ms, s.feet[i].height));
        let Some((ms, lowest)) = heights().min_by(|a, b| a.1.total_cmp(&b.1)) else {
            continue;
        };
        if lowest > near {
            let missing = round(lowest, 1);
            problem(
                ms,
                format!("does not reach the ground, {missing} px are missing"),
            );
        }
        if lowest < -near {
            problem(ms, format!("{} px below the ground", round(-lowest, 1)));
        }
        let (ms, slid) = most_slid(samples, i, near, travel);
        if slid > allowed {
            let [slid, allowed] = [slid, allowed].map(|v| round(v, 1));
            problem(
                ms,
                format!("slides {slid} px on the ground ({allowed} px is allowed)"),
            );
        }
    }
    if found.is_empty() {
        Ok(())
    } else {
        Err(found.join("\n").into())
    }
}

/// How far a point of a foot moves along the ground while it touches it, at most,
/// and when it has done so. `travel`: how many px further the next round is.
fn most_slid(samples: &[Sample], foot: usize, near: f64, travel: f64) -> (f64, f64) {
    let mut most = (0.0, 0.0);
    for point in 0..3 {
        // A second round, for a foot may stand on over the seam.
        let mut touched: Option<(f64, f64)> = None;
        for round in [0.0, travel] {
            for sample in samples {
                let [x, y] = sample.feet[foot].sole[point];
                if -y > near {
                    touched = None;
                    continue;
                }
                let x = x + round;
                let (low, high) = touched.map_or((x, x), |(a, b)| (a.min(x), b.max(x)));
                touched = Some((low, high));
                if high - low > most.1 {
                    most = (sample.ms, high - low);
                }
            }
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use piying::Motion;

    use super::*;
    use crate::gait::{
        self,
        tests::{RUN, SHOE, character},
    };
    use crate::numbers::Numbers;

    /// What is wrong with a run whose root is moved; both in lengths of the leg.
    fn told(moved: impl Fn(Pair) -> Pair) -> Result<(), String> {
        let character = character(SHOE);
        let text = gait::make(&character, &Numbers::parse(RUN).unwrap()).unwrap();
        let mut parts = text.split(r#""to":["#);
        let start = parts.next().unwrap();
        let (before, travel) = start.split_once(r#""travel":["#).unwrap();
        let (travel, after) = travel.split_once(',').unwrap();
        let [travel, _] = moved([travel.parse().unwrap(), 0.0]);
        let mut text = format!(r#"{before}"travel":[{travel},{after}"#);
        for part in parts {
            let (to, rest) = part.split_once(']').unwrap();
            let (x, y) = to.split_once(',').unwrap();
            let to = moved([x, y].map(|v| v.trim().parse().unwrap()));
            write!(text, r#""to":{to:?}{rest}"#).unwrap();
        }
        let legs = legs::find(&character).unwrap();
        let puppet = Puppet::new(character, Motion::parse(&text).unwrap()).unwrap();
        problems(&puppet, &legs, &samples(&puppet, &legs)).map_err(|Failure(why)| why)
    }

    /// The px that the message names for each foot, `#` standing for them in `what`.
    fn px(why: &str, what: &str) -> [f64; 2] {
        let (before, after) = what.split_once('#').unwrap();
        SIDES.map(|side| {
            let found = why.lines().find_map(|line| {
                let (ms, rest) = line
                    .strip_prefix(&format!("{side} foot at "))?
                    .split_once(" ms: ")?;
                assert!((0.0..640.0).contains(&ms.parse::<f64>().unwrap()), "{line}");
                let (px, _) = rest.strip_prefix(before)?.split_once(after)?;
                px.parse().ok()
            });
            found.unwrap_or_else(|| panic!("{side}: {why}"))
        })
    }

    #[test]
    fn a_foot_that_slides_sinks_or_floats_is_told() {
        assert_eq!(told(|to| to), Ok(()));
        // 15% too far in each round: the feet are dragged along.
        let slides = told(|[x, y]| [x * 1.15, y]).unwrap_err();
        for px in px(&slides, "slides # px on the ground") {
            assert!((2.0..20.0).contains(&px), "{slides}");
        }
        // y goes down.
        let sinks = told(|[x, y]| [x, y + 0.05]).unwrap_err();
        let floats = told(|[x, y]| [x, y - 0.05]).unwrap_err();
        let floating = "does not reach the ground, # px are missing";
        for (why, what) in [(sinks, "# px below the ground"), (floats, floating)] {
            for px in px(&why, what) {
                assert!((px - 5.0).abs() < 0.5, "{why}");
            }
        }
    }
}
