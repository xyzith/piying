//! The numbers of a run or a walk (docs/tool.md).

use piying::read::{Field, Object};
use piying::{Character, Error, Shape, json};

use crate::Failure;
use crate::legs::{self, Leg, Pair};
use crate::text::{Track, key};

/// In ms.
pub const LATEST: f64 = 60_000.0;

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
    pub stretch: Option<f64>,
    pub shoulder: Option<f64>,
    pub loose: Vec<Loose>,
    pub soft: Vec<Soft>,
    /// Name of a skirt → how many ms its hem is late.
    pub hem: Vec<(String, f64)>,
    pub blur: Option<Blur>,
}

/// A bone that goes up and down later than the body.
pub struct Follow {
    pub bone: String,
    /// In ms.
    pub late: f64,
    pub swing: f64,
}

/// A place within a picture that goes along with the body later.
pub struct Loose {
    pub name: String,
    pub at: Pair,
    pub swing: Pair,
    pub late: f64,
}

/// A soft part that follows the body. Pairs are for the root and the tip.
pub struct Soft {
    pub part: String,
    pub hang: Pair,
    pub swing: Pair,
    pub late: Pair,
}

pub struct Blur {
    pub long: f64,
    pub parts: Vec<String>,
}

impl Blur {
    pub fn read(field: &Field) -> Result<Self, Error> {
        let blur = field.object(&["long", "parts"])?;
        let mut parts: Vec<String> = Vec::new();
        for part in blur.need("parts")?.some()? {
            let name = part.string()?;
            if parts.iter().any(|other| other == name) {
                return Err(part.error(format_args!("{name:?} is here twice")));
            }
            parts.push(name.into());
        }
        Ok(Self {
            long: within(&blur, "long", 1.0, 1000.0)?,
            parts,
        })
    }

    /// A track for each part: with the keys that `keys` gives for the leg it belongs to,
    /// which is sharp while its foot stands, and always the same on no leg.
    pub fn tracks(
        &self,
        character: &Character,
        legs: &[Leg; 2],
        keys: impl Fn(usize) -> Vec<String>,
    ) -> Result<Vec<Track>, Failure> {
        let track = |(name, leg): (&str, Option<usize>)| {
            let always = || vec![key(0.0, "long", self.long)];
            (name.into(), leg.map_or_else(always, &keys))
        };
        let parts = self.of_legs(character, legs)?;
        Ok(parts.into_iter().map(track).collect())
    }

    /// Each part with the leg it belongs to.
    fn of_legs(
        &self,
        character: &Character,
        legs: &[Leg; 2],
    ) -> Result<Vec<(&str, Option<usize>)>, Failure> {
        let bones = character.bones();
        (self.parts.iter().enumerate())
            .map(|(i, name)| {
                let part = part(character, &format!("blur.parts[{i}]"), name)?;
                let bone = character.parts()[part].bone;
                let mut all = std::iter::once(bone).chain(legs::above(bones, bone));
                let leg = all.find_map(|bone| legs.iter().position(|leg| leg.thigh == bone));
                Ok((name.as_str(), leg))
            })
            .collect()
    }
}

/// The number of a part of the character that the numbers name.
pub fn part(character: &Character, field: &str, name: &str) -> Result<usize, Failure> {
    (character.parts().iter().position(|part| part.name == name))
        .ok_or_else(|| format!("{field}: the character has no part {name:?}").into())
}

/// The bones of a soft part that the numbers name.
pub fn soft<'a>(character: &'a Character, field: &str, name: &str) -> Result<&'a [usize], Failure> {
    match &character.parts()[part(character, field, name)?].shape {
        Shape::Soft(soft) => Ok(&soft.bones),
        _ => Err(format!("{field}: this part is not soft, it has less than three bones").into()),
    }
}

/// Where a bone of a chain is between its root, 0, and its tip, 1.
pub fn share(i: usize, chain: &[usize]) -> f64 {
    i as f64 / (chain.len() - 1) as f64
}

/// The value at a share of the way along a list of them at even distances.
pub fn along(values: &[f64], share: f64) -> f64 {
    let at = share * (values.len() - 1) as f64;
    let i = (at as usize).min(values.len().saturating_sub(2));
    match values.get(i + 1) {
        Some(next) => values[i] + (next - values[i]) * (at - i as f64),
        None => values[i],
    }
}

/// The number of a skirt that the numbers name.
pub fn skirt(character: &Character, field: &str, name: &str) -> Result<usize, Failure> {
    let part = part(character, field, name)?;
    match character.parts()[part].shape {
        Shape::Skirt(_) => Ok(part),
        _ => Err(format!("{field}: this part is no skirt").into()),
    }
}

impl Numbers {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let json = json::parse(text)?;
        let all = Field::whole(&json).object(&[
            "ms", "step", "ground", "ahead", "height", "bounce", "lean", "sway", "foot", "knee",
            "arm", "elbow", "follow", "stretch", "shoulder", "loose", "soft", "hem", "blur",
        ])?;
        let foot = all.need("foot")?.object(&["land", "leave"])?;
        let knee = all.need("knee")?.object(&["lift", "bend"])?;
        let arm = all.need("arm")?.object(&["swing"])?;
        let elbow = all.need("elbow")?.object(&["bend", "swing"])?;
        let mut follow = Vec::new();
        for (bone, field) in under(&all, "follow")? {
            let numbers = field.object(&["late", "swing"])?;
            follow.push(Follow {
                bone: bone.into(),
                late: within(&numbers, "late", 0.0, LATEST)?,
                swing: within(&numbers, "swing", -180.0, 180.0)?,
            });
        }
        let mut loose = Vec::new();
        for (name, field) in under(&all, "loose")? {
            let numbers = field.object(&["at", "swing", "late"])?;
            loose.push(Loose {
                name: name.into(),
                at: pair_within(&numbers.need("at")?, -10.0, 10.0)?,
                swing: pair_within(&numbers.need("swing")?, -10.0, 10.0)?,
                late: within(&numbers, "late", 0.0, LATEST)?,
            });
        }
        let mut soft = Vec::new();
        for (part, field) in under(&all, "soft")? {
            let numbers = field.object(&["hang", "swing", "late"])?;
            soft.push(Soft {
                part: part.into(),
                hang: pair_within(&numbers.need("hang")?, -360.0, 360.0)?,
                swing: pair_within(&numbers.need("swing")?, -180.0, 180.0)?,
                late: pair_within(&numbers.need("late")?, 0.0, LATEST)?,
            });
        }
        let mut hem = Vec::new();
        for (part, field) in under(&all, "hem")? {
            let late = within(&field.object(&["late"])?, "late", 0.0, LATEST)?;
            hem.push((part.into(), late));
        }
        let shoulder = match all.get("shoulder") {
            Some(shoulder) => Some(within(&shoulder.object(&["swing"])?, "swing", -1.0, 1.0)?),
            None => None,
        };
        let stretch = maybe(&all, "stretch", -0.5, 0.5)?;
        let blur = all.get("blur").map(|blur| Blur::read(&blur)).transpose()?;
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
            stretch,
            shoulder,
            loose,
            soft,
            hem,
            blur,
        })
    }
}

/// What is under the names in a field that may be left out.
pub fn under<'a>(object: &Object<'a>, name: &str) -> Result<Vec<(&'a str, Field<'a>)>, Error> {
    match object.get(name) {
        Some(field) => Ok(field.entries()?.named().collect()),
        None => Ok(Vec::new()),
    }
}

pub fn within(object: &Object, name: &str, least: f64, most: f64) -> Result<f64, Error> {
    number_within(&object.need(name)?, least, most)
}

pub fn number_within(field: &Field, least: f64, most: f64) -> Result<f64, Error> {
    let n = field.number()?;
    if !(least..=most).contains(&n) {
        return Err(field.error(format_args!("expected {least} to {most}")));
    }
    Ok(n)
}

/// A number that may be left out.
pub fn maybe(object: &Object, name: &str, least: f64, most: f64) -> Result<Option<f64>, Error> {
    (object.get(name))
        .map(|field| number_within(&field, least, most))
        .transpose()
}

pub fn pair_within(field: &Field, least: f64, most: f64) -> Result<Pair, Error> {
    let pair = field.pair()?;
    if !pair.iter().all(|n| (least..=most).contains(n)) {
        return Err(field.error(format_args!("expected {least} to {most}")));
    }
    Ok(pair)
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
