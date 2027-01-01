//! The numbers of a run or a walk (docs/tool.md).

use piying::read::{Field, Object};
use piying::{Error, json};

/// Lengths are in lengths of the leg, angles in degrees.
pub struct Numbers {
    pub ms: f64,
    pub step: f64,
    /// The share of the round that each foot is on the ground.
    pub ground: f64,
    pub ahead: f64,
    pub height: f64,
    pub bounce: f64,
    pub lean: f64,
    pub sway: f64,
    pub land: f64,
    pub leave: f64,
    pub knee_lift: f64,
    pub knee_bend: f64,
    pub arm_swing: f64,
    pub elbow_bend: f64,
    pub elbow_swing: f64,
    pub follow: Vec<Follow>,
}

/// A bone that goes up and down later than the body.
pub struct Follow {
    pub bone: String,
    /// In ms.
    pub late: f64,
    pub swing: f64,
}

impl Numbers {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let json = json::parse(text)?;
        let all = Field::whole(&json).object(&[
            "ms", "step", "ground", "ahead", "height", "bounce", "lean", "sway", "foot", "knee",
            "arm", "elbow", "follow",
        ])?;
        let foot = all.need("foot")?.object(&["land", "leave"])?;
        let knee = all.need("knee")?.object(&["lift", "bend"])?;
        let arm = all.need("arm")?.object(&["swing"])?;
        let elbow = all.need("elbow")?.object(&["bend", "swing"])?;
        let mut follow = Vec::new();
        if let Some(field) = all.get("follow") {
            for (bone, field) in field.entries()?.named() {
                let numbers = field.object(&["late", "swing"])?;
                follow.push(Follow {
                    bone: bone.into(),
                    late: within(&numbers, "late", 0.0, 60_000.0)?,
                    swing: within(&numbers, "swing", -180.0, 180.0)?,
                });
            }
        }
        Ok(Self {
            ms: within(&all, "ms", 100.0, 60_000.0)?,
            step: within(&all, "step", 0.01, 10.0)?,
            ground: within(&all, "ground", 0.1, 0.9)?,
            ahead: within(&all, "ahead", -1.0, 1.0)?,
            height: within(&all, "height", 0.1, 2.0)?,
            bounce: within(&all, "bounce", 0.0, 1.0)?,
            lean: within(&all, "lean", -90.0, 90.0)?,
            sway: within(&all, "sway", -90.0, 90.0)?,
            land: within(&foot, "land", 0.0, 80.0)?,
            leave: within(&foot, "leave", 0.0, 80.0)?,
            knee_lift: within(&knee, "lift", -90.0, 150.0)?,
            knee_bend: within(&knee, "bend", 0.0, 160.0)?,
            arm_swing: within(&arm, "swing", -180.0, 180.0)?,
            elbow_bend: within(&elbow, "bend", 0.0, 160.0)?,
            elbow_swing: within(&elbow, "swing", -160.0, 160.0)?,
            follow,
        })
    }
}

fn within(object: &Object, name: &str, least: f64, most: f64) -> Result<f64, Error> {
    let field = object.need(name)?;
    let n = field.number()?;
    if !(least..=most).contains(&n) {
        return Err(field.error(format_args!("expected {least} to {most}")));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_number_names_the_field() {
        let run = include_str!("../../../web/demo/run.numbers.json");
        let error = |from: &str, to: &str| {
            assert!(run.contains(from), "{from}");
            let wrong = Numbers::parse(&run.replace(from, to)).err();
            wrong.expect("an error").to_string()
        };
        assert!(Numbers::parse(run).is_ok());
        let message = error("\"ground\": 0.36", "\"ground\": 0.95");
        assert_eq!(message, "ground: expected 0.1 to 0.9");
        assert!(error("\"land\": 8, ", "").starts_with("foot.land"));
        let message = error("\"ms\"", "\"follow\": {\"hair\": {\"late\": 1}}, \"ms\"");
        assert!(message.starts_with("follow.hair.swing"), "{message}");
    }
}
