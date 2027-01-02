//! Poses written by hand, for a motion that plays once (docs/tool.md).

use piying::read::Field;
use piying::{Error, json};

use crate::legs::{Pair, SIDES};
use crate::numbers::{Blur, LATEST, maybe, number_within, pair_within, under, within};

/// How far the shares of a mix may be from 1 together: they are written by hand.
const ROUNDED: f64 = 1e-3;

/// Lengths are in lengths of the leg, angles in degrees.
pub struct Poses {
    /// Name → path, seen from the file of the poses.
    pub motions: Vec<(String, String)>,
    pub soft: Vec<Late>,
    pub blur: Option<Blur>,
    /// At least two, the first at 0 ms.
    pub poses: Vec<Written>,
}

/// A soft part that goes on by itself.
pub struct Late {
    pub part: String,
    /// How many ms the tip is behind the root.
    pub late: f64,
    pub more: f64,
}

/// A pose. What is not written in it comes from `mix`, or is as at rest.
#[derive(Default)]
pub struct Written {
    pub ms: f64,
    pub mix: Vec<Mixed>,
    pub x: Option<f64>,
    pub height: Option<f64>,
    pub lean: Option<f64>,
    pub head: Option<f64>,
    pub stretch: Option<f64>,
    /// The near one and the far one, as all pairs of limbs.
    pub arm: [Option<f64>; 2],
    pub elbow: [Option<f64>; 2],
    pub foot: [Option<Foot>; 2],
    pub bones: Vec<(String, f64)>,
    /// From the root to the tip.
    pub soft: Vec<(String, Vec<f64>)>,
    pub loose: Vec<(String, Pair)>,
    pub hem: Vec<(String, f64)>,
    pub shown: Vec<(String, Option<String>)>,
}

/// A moment of another motion.
pub struct Mixed {
    /// Its number in `motions`.
    pub motion: usize,
    pub ms: f64,
    pub share: f64,
    /// The share for the tips of soft parts.
    pub tip: f64,
}

pub struct Foot {
    /// Left out, it is where it was, and `slide` further.
    pub x: Option<f64>,
    pub slide: Option<f64>,
    pub angle: f64,
    pub lift: f64,
}

impl Poses {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let json = json::parse(text)?;
        let all = Field::whole(&json).object(&["motions", "soft", "blur", "poses"])?;
        let mut motions: Vec<(String, String)> = Vec::new();
        for (name, path) in under(&all, "motions")? {
            motions.push((name.into(), path.string()?.into()));
        }
        let mut soft = Vec::new();
        for (part, field) in under(&all, "soft")? {
            let numbers = field.object(&["late", "more"])?;
            soft.push(Late {
                part: part.into(),
                late: within(&numbers, "late", 0.0, LATEST)?,
                more: within(&numbers, "more", 0.0, 10.0)?,
            });
        }
        let list = all.need("poses")?;
        let mut poses: Vec<Written> = Vec::new();
        for field in list.list()? {
            let pose = written(&field, &motions, poses.last())?;
            poses.push(pose);
        }
        if poses.len() < 2 {
            return Err(list.error("expected at least two"));
        }
        Ok(Self {
            motions,
            soft,
            blur: all.get("blur").map(|blur| Blur::read(&blur)).transpose()?,
            poses,
        })
    }

    /// When the last one is, and with it the motion over.
    pub fn end(&self) -> f64 {
        self.poses[self.poses.len() - 1].ms
    }
}

fn written(
    field: &Field,
    motions: &[(String, String)],
    before: Option<&Written>,
) -> Result<Written, Error> {
    let pose = field.object(&[
        "ms", "mix", "x", "height", "lean", "head", "stretch", "arm", "elbow", "foot", "bones",
        "soft", "loose", "hem", "shown",
    ])?;
    let at = pose.need("ms")?;
    let ms = number_within(&at, 0.0, LATEST)?;
    match before {
        None if ms != 0.0 => return Err(at.error("the first pose is at 0")),
        Some(before) if ms <= before.ms => {
            return Err(at.error("expected a later time than the one before"));
        }
        _ => {}
    }
    let mix = match pose.get("mix") {
        Some(mix) => mixed(&mix, motions)?,
        None => Vec::new(),
    };
    let angles = |name: &str, least: f64| -> Result<[Option<f64>; 2], Error> {
        let Some(field) = pose.get(name) else {
            return Ok([None; 2]);
        };
        let sides = field.object(&SIDES)?;
        let [near, far] = SIDES.map(|side| maybe(&sides, side, least, 360.0));
        Ok([near?, far?])
    };
    // Only a mix gives the feet that are not written.
    let feet = match pose.get("foot") {
        None if !mix.is_empty() => None,
        _ => Some(pose.need("foot")?.object(&SIDES)?),
    };
    let foot = |side: &str| -> Result<Option<Foot>, Error> {
        match &feet {
            Some(feet) if mix.is_empty() || feet.get(side).is_some() => {
                foot(&feet.need(side)?, before.is_none()).map(Some)
            }
            _ => Ok(None),
        }
    };
    let [near, far] = SIDES.map(foot);
    let foot = [near?, far?];
    let mut bones = Vec::new();
    for (name, angle) in under(&pose, "bones")? {
        bones.push((name.into(), number_within(&angle, -720.0, 720.0)?));
    }
    let mut soft = Vec::new();
    for (name, field) in under(&pose, "soft")? {
        let angles = field.some()?;
        let angles = angles.iter().map(|a| number_within(a, -720.0, 720.0));
        soft.push((name.into(), angles.collect::<Result<_, _>>()?));
    }
    let mut loose = Vec::new();
    for (name, to) in under(&pose, "loose")? {
        loose.push((name.into(), pair_within(&to, -10.0, 10.0)?));
    }
    let mut hem = Vec::new();
    for (name, turn) in under(&pose, "hem")? {
        hem.push((name.into(), number_within(&turn, -180.0, 180.0)?));
    }
    let mut shown = Vec::new();
    for (name, part) in under(&pose, "shown")? {
        let part = match part.is_null() {
            true => None,
            false => Some(part.string()?.into()),
        };
        shown.push((name.into(), part));
    }
    Ok(Written {
        ms,
        x: maybe(&pose, "x", -1000.0, 1000.0)?,
        height: maybe(&pose, "height", 0.0, 10.0)?,
        lean: maybe(&pose, "lean", -360.0, 360.0)?,
        head: maybe(&pose, "head", -360.0, 360.0)?,
        stretch: maybe(&pose, "stretch", 0.1, 10.0)?,
        arm: angles("arm", -360.0)?,
        elbow: angles("elbow", 0.0)?,
        mix,
        foot,
        bones,
        soft,
        loose,
        hem,
        shown,
    })
}

fn mixed(field: &Field, motions: &[(String, String)]) -> Result<Vec<Mixed>, Error> {
    let mut mix = Vec::new();
    for item in field.some()? {
        let item = item.object(&["motion", "ms", "share", "tip"])?;
        let names = motions.iter().map(|(name, _)| name.as_str());
        let share = maybe(&item, "share", 0.0, 1.0)?.unwrap_or(1.0);
        mix.push(Mixed {
            motion: item.need("motion")?.one_of("motion", names)?,
            ms: within(&item, "ms", 0.0, LATEST)?,
            share,
            tip: maybe(&item, "tip", 0.0, 1.0)?.unwrap_or(share),
        });
    }
    let add_up = |share: fn(&Mixed) -> f64| {
        let sum: f64 = mix.iter().map(share).sum();
        (sum - 1.0).abs() <= ROUNDED
    };
    if !add_up(|one| one.share) {
        return Err(field.error("the shares have to add up to 1"));
    }
    if !add_up(|one| one.tip) {
        return Err(field.error("the shares for the tips have to add up to 1"));
    }
    let sums = [
        mix.iter().map(|one| one.share).sum::<f64>(),
        mix.iter().map(|one| one.tip).sum(),
    ];
    for one in &mut mix {
        one.share /= sums[0];
        one.tip /= sums[1];
    }
    Ok(mix)
}

fn foot(field: &Field, first: bool) -> Result<Foot, Error> {
    let foot = field.object(&["x", "angle", "lift", "slide"])?;
    let slide = maybe(&foot, "slide", -1000.0, 1000.0)?;
    if let (Some(slide), true) = (foot.get("slide"), first) {
        return Err(slide.error("there is no pose before this one"));
    }
    let x = match slide {
        Some(_) => maybe(&foot, "x", -1000.0, 1000.0)?,
        None => Some(within(&foot, "x", -1000.0, 1000.0)?),
    };
    Ok(Foot {
        x,
        slide,
        angle: maybe(&foot, "angle", -180.0, 180.0)?.unwrap_or(0.0),
        lift: maybe(&foot, "lift", 0.0, 10.0)?.unwrap_or(0.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_pose_names_the_field() {
        let good = r#"{"motions":{"walk":"walk.json"},"soft":{"tail":{"late":150,"more":1.3}},
            "poses":[{"ms":0,"foot":{"near":{"x":0},"far":{"x":0.1}}},
            {"ms":90,"mix":[{"motion":"walk","ms":5,"share":0.4,"tip":1},
            {"motion":"walk","ms":9,"share":0.6,"tip":0}],"soft":{"tail":[1,2]}}]}"#;
        assert!(Poses::parse(good).is_ok());
        for (from, to, message) in [
            (r#""late":150,"#, "", "soft.tail.late: it is missing"),
            (
                r#""ms":0"#,
                r#""ms":1"#,
                "poses[0].ms: the first pose is at 0",
            ),
            (
                r#""ms":90"#,
                r#""ms":0"#,
                "poses[1].ms: expected a later time than the one before",
            ),
            (
                r#","far":{"x":0.1}"#,
                "",
                "poses[0].foot.far: it is missing",
            ),
            (
                r#"{"x":0}"#,
                r#"{"slide":0}"#,
                "poses[0].foot.near.slide: there is no pose before this one",
            ),
            (
                r#""share":0.4"#,
                r#""share":0.3"#,
                "poses[1].mix: the shares have to add up to 1",
            ),
            (
                r#""tip":0"#,
                r#""tip":1"#,
                "poses[1].mix: the shares for the tips have to add up to 1",
            ),
            (
                r#"{"motion":"walk","ms":5"#,
                r#"{"motion":"run","ms":5"#,
                "poses[1].mix[0].motion: there is no motion \"run\"",
            ),
            ("[1,2]", "[]", "poses[1].soft.tail: expected at least one"),
        ] {
            assert!(good.contains(from), "{from}");
            let wrong = Poses::parse(&good.replacen(from, to, 1)).err();
            assert_eq!(wrong.expect(message).to_string(), message);
        }
    }
}
