use crate::motion::Order;
use crate::{Bend, Bone, Character, Error, Motion, Part};

/// A character with a motion that fits it.
#[derive(Clone, Debug)]
pub struct Puppet {
    character: Character,
    motion: Motion,
    /// For each bone, which of the motion's `bones` moves it.
    moved_by: Vec<Option<usize>>,
    /// The motion's `order` with the parts' numbers: the part, the one beside, in front of it.
    order: Vec<Vec<(usize, usize, bool)>>,
}

/// How the puppet is at one time. Reused for the next, it needs no new memory.
#[derive(Clone, Debug, Default)]
pub struct Pose {
    /// Where the character is, over all rounds. Add it to every point and joint.
    pub root: [f64; 2],
    /// Where the points of all parts are, part after part as in the character.
    pub points: Vec<[f32; 2]>,
    /// The parts' numbers from back to front.
    pub order: Vec<u32>,
    /// Where the joint of each bone is.
    pub joints: Vec<[f32; 2]>,
    places: Vec<Place>,
}

/// Where a bone is: its joint, and how far it has turned in all.
#[derive(Clone, Copy, Debug)]
struct Place {
    joint: [f64; 2],
    /// Sine and cosine.
    turn: (f64, f64),
}

impl Place {
    /// What a bone without a parent hangs on.
    const ORIGIN: Self = Self {
        joint: [0.0; 2],
        turn: (0.0, 1.0),
    };

    fn of(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = self.turn;
        let [jx, jy] = self.joint;
        [jx + cos * x - sin * y, jy + sin * x + cos * y]
    }
}

impl Puppet {
    pub fn new(character: Character, motion: Motion) -> Result<Self, Error> {
        let mut moved_by = vec![None; character.bones.len()];
        for (i, (name, _)) in motion.bones.iter().enumerate() {
            let bone = character.bones.iter().position(|b| b.name == *name);
            let bone = bone.ok_or_else(|| {
                Error(format!(
                    "motion.bones.{name}: the character has no such bone"
                ))
            })?;
            moved_by[bone] = Some(i);
        }
        let order = (motion.order.iter().enumerate())
            .map(|(i, entry)| moves(&character, i, entry))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            character,
            motion,
            moved_by,
            order,
        })
    }

    pub fn character(&self) -> &Character {
        &self.character
    }

    pub fn motion(&self) -> &Motion {
        &self.motion
    }

    /// How it is `ms` after the start of the motion. A loop goes on round after
    /// round, each `travel` further; a motion without loop stays at its end.
    pub fn pose(&self, ms: f64, pose: &mut Pose) {
        let Self {
            character, motion, ..
        } = self;
        // No time at all is the start, rather than points that are no numbers.
        let (round, t) = motion.time(if ms.is_finite() { ms } else { 0.0 });

        let root = motion.root_at(t);
        pose.root = [0, 1].map(|n| (root[n] + round * motion.travel[n]) * character.unit);

        self.place_bones(t, &mut pose.places);
        let small = |p: [f64; 2]| p.map(|v| v as f32);
        pose.joints.clear();
        pose.joints
            .extend(pose.places.iter().map(|place| small(place.joint)));

        pose.points.clear();
        for part in &character.parts {
            let first = pose.places[part.bone];
            let on_bone = |p: &[f64; 2]| [p[0] - part.joint[0], p[1] - part.joint[1]];
            let points = part.points.iter().map(on_bone);
            match &part.bend {
                None => pose.points.extend(points.map(|p| small(first.of(p)))),
                Some(bend) => {
                    let bone = &character.bones[bend.bone];
                    let second = pose.places[bend.bone];
                    let limb = Limb::new(first, second, bone.at, self.angle(bend.bone, t), bend);
                    pose.points.extend(points.map(|p| small(limb.of(p))));
                }
            }
        }

        pose.order.clear();
        pose.order.extend(0..character.parts.len() as u32);
        let entry = motion.order.partition_point(|entry| entry.ms <= t);
        if entry > 0 {
            for &(part, beside, over) in &self.order[entry - 1] {
                let place = |order: &[u32], part: usize| {
                    let at = order.iter().position(|&p| p == part as u32);
                    at.expect("every part is in the order")
                };
                let from = place(&pose.order, part);
                pose.order.remove(from);
                let to = place(&pose.order, beside) + usize::from(over);
                pose.order.insert(to, part as u32);
            }
        }
    }

    /// The angle of a bone against its parent, in degrees.
    fn angle(&self, bone: usize, t: f64) -> f64 {
        let moved =
            self.moved_by[bone].map_or(0.0, |i| self.motion.angle_at(&self.motion.bones[i].1, t));
        self.character.bones[bone].angle + moved
    }

    fn place_bones(&self, t: f64, places: &mut Vec<Place>) {
        places.clear();
        for (i, Bone { parent, at, .. }) in self.character.bones.iter().enumerate() {
            let (sin, cos) = self.angle(i, t).to_radians().sin_cos();
            let parent = parent.map_or(Place::ORIGIN, |p| places[p]);
            let (s, c) = parent.turn;
            places.push(Place {
                joint: parent.of(*at),
                turn: (s * cos + c * sin, c * cos - s * sin),
            });
        }
    }
}

fn moves(
    character: &Character,
    entry: usize,
    order: &Order,
) -> Result<Vec<(usize, usize, bool)>, Error> {
    let number = |i: usize, field: &str, name: &str| {
        let part = character.parts.iter().position(|p: &Part| p.name == name);
        part.ok_or_else(|| {
            Error(format!(
                "motion.order[{entry}].moves[{i}].{field}: the character has no part {name:?}"
            ))
        })
    };
    (order.moves.iter().enumerate())
        .map(|(i, m)| {
            let side = if m.over { "over" } else { "under" };
            Ok((
                number(i, "part", &m.part)?,
                number(i, side, &m.beside)?,
                m.over,
            ))
        })
        .collect()
}

/// A part on two bones. Before the bend it is fixed to the first bone, after it
/// to the second; between, its middle line is an arc that touches both lines, so
/// it goes smoothly from one into the other and every point keeps its distance
/// from the middle line.
struct Limb {
    first: Place,
    second: Place,
    /// The second joint in the first bone's space.
    knee: [f64; 2],
    /// Where the limb points to when straight, length 1.
    along: [f64; 2],
    /// From the first joint to the second.
    length: f64,
    /// Half the length of the bend.
    half: f64,
    /// How far it bends, from -π to π.
    angle: f64,
    /// That of the arc; without a use when the limb is straight.
    radius: f64,
}

impl Limb {
    fn new(first: Place, second: Place, knee: [f64; 2], degrees: f64, bend: &Bend) -> Self {
        let length = knee[0].hypot(knee[1]);
        let half = bend.length / 2.0;
        let angle = ((degrees + 180.0).rem_euclid(360.0) - 180.0).to_radians();
        Self {
            first,
            second,
            knee,
            along: knee.map(|v| v / length),
            length,
            half,
            angle,
            radius: half / (angle / 2.0).tan(),
        }
    }

    /// Where a point of the straight limb, in the first bone's space, is.
    fn of(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [ax, ay] = self.along;
        // From the knee on, and to the side of the middle line.
        let on = ax * x + ay * y - self.length;
        let side = ax * y - ay * x;
        let Self {
            half,
            angle,
            radius,
            ..
        } = *self;
        if on <= -half {
            return self.first.of([x, y]);
        }
        if on >= half {
            return self.second.of([x - self.knee[0], y - self.knee[1]]);
        }
        let share = (on + half) / (2.0 * half);
        let (sin, cos) = (share * angle).sin_cos();
        let (arc_on, arc_side) = if angle.abs() < 1e-9 {
            (on, 0.0)
        } else {
            (radius * sin - half, radius * (1.0 - cos))
        };
        let on = arc_on - side * sin;
        let side = arc_side + side * cos;
        self.first.of([
            self.knee[0] + ax * on - ay * side,
            self.knee[1] + ay * on + ax * side,
        ])
    }
}
