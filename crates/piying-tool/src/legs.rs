//! The legs of a character: which bones they are, and how a foot rolls.

use std::f64::consts::PI;

use piying::{Bone, Character, Motion, Pose, Puppet};

use crate::Failure;

pub const SIDES: [&str; 2] = ["near", "far"];

/// A point or a way, x and y.
pub type Pair = [f64; 2];

/// The numbers of a leg's bones, and its lengths in px.
pub struct Leg {
    pub thigh: usize,
    pub shin: usize,
    pub foot: usize,
    /// Heel, ball and tip.
    pub sole: [usize; 3],
    pub roll: Roll,
    /// The knee in the space of the thigh, and the ankle in that of the shin.
    pub knee: Pair,
    pub ankle: Pair,
    /// Where the joint of the hip is at rest, and how far what it hangs on is turned.
    pub hip: Pair,
    pub turned: f64,
}

impl Leg {
    /// How far the ankle can be from the hip.
    pub fn reach(&self) -> f64 {
        length(self.knee) + length(self.ankle)
    }

    /// From the hip to the sole when it is straight and the foot flat.
    pub fn length(&self) -> f64 {
        self.reach() + self.roll.on(self.roll.flat).1[1]
    }

    /// The leg whose ankle is at a place from the hip, with the knee to the front, and
    /// how many px it is too short for that; then it points there. `foot`: the angle of
    /// the foot, in radians.
    pub fn reach_to(&self, ankle: Pair, foot: f64) -> (Stand, f64) {
        let [upper, lower] = [self.knee, self.ankle].map(length);
        let far = length(ankle);
        let d = far.clamp((upper - lower).abs().max(1e-6), upper + lower);
        let corner = |a: f64, b: f64, c: f64| {
            ((a * a + b * b - c * c) / (2.0 * a * b))
                .clamp(-1.0, 1.0)
                .acos()
        };
        let thigh = (-ankle[0]).atan2(ankle[1]) - corner(upper, d, lower);
        let shin = PI - corner(upper, lower, d);
        (
            [thigh, shin, foot - thigh - shin],
            (far - self.reach()).max(0.0),
        )
    }

    /// The angles of the three bones against those they hang on, in radians: a bone need
    /// not point straight down when it has not turned.
    pub fn against_rest(&self, [thigh, shin, foot]: Stand) -> [f64; 3] {
        let [upper, lower] = [self.knee, self.ankle].map(|[x, y]| (-x).atan2(y));
        [
            thigh - upper - self.turned,
            shin - lower + upper,
            foot + lower,
        ]
    }
}

/// How a leg stands: where thigh and shin point, clockwise from straight down
/// (the shin against the thigh), and the foot against the shin, in radians.
pub type Stand = [f64; 3];

/// The length of the legs: what lengths are measured in. They hardly differ.
pub fn size([near, far]: &[Leg; 2]) -> f64 {
    (near.length() + far.length()) / 2.0
}

/// The middle between the hips at rest, along y.
pub fn hips([near, far]: &[Leg; 2]) -> f64 {
    (near.hip[1] + far.hip[1]) / 2.0
}

pub fn length([x, y]: Pair) -> f64 {
    x.hypot(y)
}

/// Left, top, right and bottom.
pub fn bounds(points: impl IntoIterator<Item = Pair>) -> [f64; 4] {
    let none = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    points.into_iter().fold(none, |[l, t, r, b], [x, y]| {
        [l.min(x), t.min(y), r.max(x), b.max(y)]
    })
}

/// Turned clockwise by an angle in radians.
pub fn turn([x, y]: Pair, angle: f64) -> Pair {
    let (sin, cos) = angle.sin_cos();
    [cos * x - sin * y, sin * x + cos * y]
}

/// The number of a bone the tool needs.
pub fn bone(character: &Character, name: &str) -> Result<usize, Failure> {
    (character.bones().iter().position(|b| b.name == name))
        .ok_or_else(|| format!("skeleton.bones: the tool needs a bone {name:?}").into())
}

/// The number of a bone that has to hang on the bone `on`.
pub fn hanging(character: &Character, name: &str, on: usize) -> Result<usize, Failure> {
    let bones = character.bones();
    let i = bone(character, name)?;
    if bones[i].parent != Some(on) {
        let on = &bones[on].name;
        return Err(format!("skeleton.bones: {name:?} has to hang on {on:?}").into());
    }
    Ok(i)
}

/// The bones that a bone hangs on, from the nearest to the first.
pub fn above(bones: &[Bone], bone: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(bones[bone].parent, |&i| bones[i].parent)
}

/// An error if a thigh hangs on a bone that moves: the legs are worked out from a hip that
/// does not.
pub fn hang_still(
    character: &Character,
    legs: &[Leg; 2],
    moves: impl Fn(usize) -> bool,
) -> Result<(), Failure> {
    let bones = character.bones();
    for leg in legs {
        if let Some(above) = above(bones, leg.thigh).find(|&bone| moves(bone)) {
            let [thigh, above] = [leg.thigh, above].map(|i| &bones[i].name);
            return Err(format!(
                "skeleton.bones: {thigh:?} may not hang on {above:?}, which moves"
            )
            .into());
        }
    }
    Ok(())
}

/// The near one and the far one.
pub fn find(character: &Character) -> Result<[Leg; 2], Failure> {
    let rest = Motion::parse(r#"{"motion":{"ms":1}}"#)?;
    let mut pose = Pose::default();
    Puppet::new(character.clone(), rest)?.pose(0.0, &mut pose);
    let [near, far] = SIDES.map(|side| leg(character, &pose, side));
    Ok([near?, far?])
}

fn leg(character: &Character, rest: &Pose, side: &str) -> Result<Leg, Failure> {
    let bones = character.bones();
    let hanging = |name: &str, on: usize| hanging(character, &format!("{name}_{side}"), on);
    let thigh = bone(character, &format!("thigh_{side}"))?;
    let shin = hanging("shin", thigh)?;
    let foot = hanging("foot", shin)?;
    let sole = [
        hanging("heel", foot)?,
        hanging("ball", foot)?,
        hanging("tip", foot)?,
    ];
    for [behind, before] in [[sole[0], sole[1]], [sole[1], sole[2]]] {
        if bones[behind].at[0] >= bones[before].at[0] {
            let [behind, before] = [behind, before].map(|i| &bones[i].name);
            return Err(
                format!("skeleton.bones: {before:?} has to be to the right of {behind:?}").into(),
            );
        }
    }
    for i in [shin, foot] {
        if bones[i].at == [0.0; 2] {
            let name = &bones[i].name;
            return Err(format!(
                "skeleton.bones: {name:?} is at the joint of the bone it hangs on"
            )
            .into());
        }
    }
    Ok(Leg {
        thigh,
        shin,
        foot,
        sole,
        roll: Roll::new(sole.map(|i| bones[i].at)),
        knee: bones[shin].at,
        ankle: bones[foot].at,
        hip: rest.joints[thigh].map(f64::from),
        turned: above(bones, thigh)
            .map(|i| bones[i].angle.to_radians())
            .sum(),
    })
}

/// A foot that rolls over its sole without sliding.
pub struct Roll {
    /// The points it can stand on, from the back to the front, in the space of the foot,
    /// each with its distance along the ground from the first.
    points: Vec<(Pair, f64)>,
    /// The angle in radians at which it stands on its heel and the next point.
    pub flat: f64,
}

impl Roll {
    fn new([heel, ball, tip]: [Pair; 3]) -> Self {
        let slope = |from: Pair, to: Pair| (to[1] - from[1]).atan2(to[0] - from[0]);
        // A ball above the line from heel to tip never touches the ground.
        let points = if slope(heel, tip) > slope(heel, ball) {
            vec![heel, tip]
        } else {
            vec![heel, ball, tip]
        };
        let flat = -slope(points[0], points[1]);
        let mut along = 0.0;
        let mut before = heel;
        let on_ground = |p: Pair| {
            along += length([p[0] - before[0], p[1] - before[1]]);
            before = p;
            (p, along)
        };
        Self {
            points: points.into_iter().map(on_ground).collect(),
            flat,
        }
    }

    /// The point it stands on at an angle in radians: its place along the ground
    /// from where the heel landed, and the way to it from the ankle.
    pub fn on(&self, angle: f64) -> (f64, Pair) {
        let low = self.points.iter().map(|&(p, x)| (x, turn(p, angle)));
        low.max_by(|a, b| a.1[1].total_cmp(&b.1[1]))
            .expect("a sole has points")
    }

    /// How far along the ground the ankle is from where it is when the foot lies flat,
    /// and the way from it to the point the foot stands on.
    pub fn ankle(&self, angle: f64) -> (f64, Pair) {
        let (from, [flat, _]) = self.on(self.flat);
        let (to, sole) = self.on(angle);
        (flat + to - from - sole[0], sole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rolling_foot_stays_where_it_is() {
        for tip in [[46.0, 12.0], [46.0, 24.0]] {
            let roll = Roll::new([[-20.0, 18.0], [28.0, 21.0], tip]);
            // The ankle moves evenly with the angle: no jump where the point changes.
            let ankle = |degrees: f64| {
                let (x, [dx, dy]) = roll.on(degrees.to_radians());
                [x - dx, -dy]
            };
            for i in -300..600 {
                let [a, b] = [ankle(f64::from(i) / 10.0), ankle(f64::from(i + 1) / 10.0)];
                assert!(length([a[0] - b[0], a[1] - b[1]]) < 0.1, "at {i}");
            }
        }
    }
}
