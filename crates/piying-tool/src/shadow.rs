//! The numbers for a shadow on the ground.

use piying::Puppet;

use crate::check::Sample;
use crate::legs::{self, Leg};
use crate::round;

/// A foot so high above the ground, in lengths of the leg, no longer widens the shadow.
const GONE: f64 = 0.25;

/// The text of the file, at the times of the samples.
pub fn make(puppet: &Puppet, legs: &[Leg; 2], samples: &[Sample]) -> String {
    let gone = GONE * legs::size(legs);
    // Under the body it is as wide as a foot is long.
    let bones = puppet.character().bones();
    let [heel, _, tip] = legs[0].sole.map(|bone| bones[bone].at[0]);
    let half = (tip - heel) / 2.0;
    let entries: Vec<String> = (samples.iter())
        .map(|Sample { ms, feet, hip }| {
            let [mut left, mut right] = [hip - half, hip + half];
            for foot in feet {
                let close = (1.0 - foot.height / gone).clamp(0.0, 1.0);
                left += close * (foot.ends[0] - left).min(0.0);
                right += close * (foot.ends[1] - right).max(0.0);
            }
            let [x, width] = [(left + right) / 2.0, right - left].map(|v| round(v, 2));
            let airborne = !feet.iter().any(|foot| foot.stands);
            format!(r#"{{"ms":{ms},"x":{x},"width":{width},"airborne":{airborne}}}"#)
        })
        .collect();
    format!(
        "{{\"ms\":{},\"shadow\":[\n{}\n]}}\n",
        puppet.motion().ms(),
        entries.join(",\n")
    )
}

#[cfg(test)]
mod tests {
    use piying::Motion;
    use piying::json::{self, Json};

    use super::*;
    use crate::check;
    use crate::gait::{
        self,
        tests::{RUN, SHOE, WALK, character},
    };
    use crate::numbers::Numbers;

    #[test]
    fn it_lies_under_the_feet_and_says_when_both_are_up() {
        let character = character(SHOE);
        let legs = legs::find(&character).unwrap();
        for (numbers, leaves) in [(RUN, 2), (WALK, 0)] {
            let numbers = Numbers::parse(numbers).unwrap();
            let motion = Motion::parse(&gait::make(&character, &numbers).unwrap()).unwrap();
            let puppet = Puppet::new(character.clone(), motion).unwrap();
            let samples = check::samples(&puppet, &legs, None);
            let Json::Object(file) = json::parse(&make(&puppet, &legs, &samples)).unwrap() else {
                panic!("no object");
            };
            assert_eq!(file[0], ("ms".into(), Json::Number(numbers.ms)));
            let Json::Array(shadow) = &file[1].1 else {
                panic!("no list");
            };
            assert_eq!(shadow.len(), samples.len());
            let mut up = Vec::new();
            for (entry, sample) in shadow.iter().zip(&samples) {
                let Json::Object(entry) = entry else {
                    panic!("no object");
                };
                let names: Vec<&str> = entry.iter().map(|(name, _)| name.as_str()).collect();
                assert_eq!(names, ["ms", "x", "width", "airborne"]);
                let [Json::Number(ms), Json::Number(x), Json::Number(width)] =
                    [0, 1, 2].map(|i| &entry[i].1)
                else {
                    panic!("no numbers");
                };
                assert_eq!(*ms, sample.ms);
                assert!(*width > 0.0);
                for foot in sample.feet.iter().filter(|foot| foot.height <= 0.0) {
                    assert!(x - width / 2.0 <= foot.ends[0] + 0.02, "at {ms} ms");
                    assert!(x + width / 2.0 >= foot.ends[1] - 0.02, "at {ms} ms");
                }
                up.push(!sample.feet[0].stands && !sample.feet[1].stands);
                assert_eq!(entry[3].1, Json::Bool(up[up.len() - 1]));
            }
            let begins = (0..up.len()).filter(|&i| up[i] && !up[(i + up.len() - 1) % up.len()]);
            assert_eq!(begins.count(), leaves);
        }
    }
}
