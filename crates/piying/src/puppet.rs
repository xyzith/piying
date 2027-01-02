use crate::motion::{Order, Track};
use crate::{Bend, Character, Error, Motion, Part, Shape, Skirt};

/// A character with a motion that fits it.
#[derive(Clone, Debug)]
pub struct Puppet {
    character: Character,
    motion: Motion,
    /// For each bone, which of the motion's `bones` moves it.
    moved_by: Vec<Option<usize>>,
    /// For each bone, which of the motion's `stretch` is about the parts on it.
    stretched_by: Vec<Option<usize>>,
    /// For each bone, which of the motion's `loose` move its joint, and how much of them.
    loose_bones: Vec<Vec<(usize, f64)>>,
    /// For each part, which of the motion's `loose` move its points, and which of its
    /// own `loose` says how much of them.
    loose_parts: Vec<Vec<(usize, usize)>>,
    /// For each part, which of the motion's `hems` is about it.
    hem_by: Vec<Option<usize>>,
    /// For each part that the motion's `shown` is about, its number and those of the
    /// parts drawn in its place, entry after entry.
    shown: Vec<(usize, Vec<Option<usize>>)>,
    /// The motion's `order` with the parts' numbers: the part, the one beside, in front of it.
    order: Vec<Vec<(usize, usize, bool)>>,
    /// The number of the part each entry of the motion's `blur` is about.
    blurred: Vec<usize>,
}

/// How the puppet is at one time. Reused for the next, it needs no new memory.
#[derive(Clone, Debug, Default)]
pub struct Pose {
    /// Where the character is, over all rounds. Add it to every point and joint.
    pub root: [f64; 2],
    /// Where the points of all parts are, part after part as in the character.
    pub points: Vec<[f32; 2]>,
    /// The numbers of the parts that are drawn, from back to front.
    pub order: Vec<u32>,
    /// Where the joint of each bone is.
    pub joints: Vec<[f32; 2]>,
    places: Vec<Place>,
}

/// Where the blurred parts come from, seen from the body: for each of them where its
/// points were at [`Trail::STEPS`] earlier times, evenly spread over its blur.
#[derive(Clone, Debug, Default)]
pub struct Trail {
    /// The numbers of the parts that are blurred just now.
    pub parts: Vec<u32>,
    /// Part after part as in `parts`, for each the latest time first.
    pub points: Vec<[f32; 2]>,
    places: Vec<Place>,
}

impl Trail {
    /// So close together that a limb goes in straight lines from one to the next.
    pub const STEPS: usize = 8;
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
        let Motion {
            bones,
            stretch,
            loose,
            hems,
            shown,
            blur,
            ..
        } = &motion;
        let bone = |name: &str| character.bones.iter().position(|b| b.name == name);
        let part = |name: &str| character.parts.iter().position(|p| p.name == name);

        let moved_by = by(bones, "bones", character.bones.len(), |name| {
            bone(name).ok_or("the character has no such bone")
        })?;
        let stretched_by = by(stretch, "stretch", character.bones.len(), |name| {
            let bone = bone(name).ok_or("the character has no such bone")?;
            let bends = |part: &Part| match &part.shape {
                Shape::Rigid | Shape::Skirt(_) => false,
                Shape::Limb(bend) => part.bone == bone || bend.bone == bone,
                Shape::Soft(soft) => soft.bones.contains(&bone),
            };
            match character.parts.iter().any(bends) {
                true => Err("a part on this bone bends, and can not be stretched"),
                false => Ok(bone),
            }
        })?;
        let hem_by = by(hems, "hems", character.parts.len(), |name| {
            let part = part(name).ok_or("the character has no such part")?;
            match character.parts[part].shape {
                Shape::Skirt(_) => Ok(part),
                _ => Err("this part is no skirt"),
            }
        })?;

        let track = |name: &str| loose.iter().position(|(other, _)| other == name);
        let loose_bones: Vec<Vec<_>> = (character.bones.iter())
            .map(|bone| {
                let shares = bone.loose.iter();
                shares
                    .filter_map(|(name, share)| Some((track(name)?, *share)))
                    .collect()
            })
            .collect();
        let loose_parts: Vec<Vec<_>> = (character.parts.iter())
            .map(|part| {
                let shares = part.loose.iter().enumerate();
                shares
                    .filter_map(|(i, (name, _))| Some((track(name)?, i)))
                    .collect()
            })
            .collect();
        for (i, (name, _)) in loose.iter().enumerate() {
            let on_bones = loose_bones.iter().flatten().any(|&(track, _)| track == i);
            if !on_bones && !loose_parts.iter().flatten().any(|&(track, _)| track == i) {
                return Err(wrong("loose", name, "nothing of the character goes by it"));
            }
        }

        let shown = (shown.iter())
            .map(|(name, entries)| {
                let slot = part(name)
                    .ok_or_else(|| wrong("shown", name, "the character has no such part"))?;
                if let Some(other) = character.parts[slot].instead_of {
                    let other = &character.parts[other].name;
                    let what = format!("it stands instead of {other:?}: name that one");
                    return Err(wrong("shown", name, &what));
                }
                let drawn = entries.iter().enumerate().map(|(i, entry)| {
                    let Some(wanted) = &entry.part else {
                        return Ok(None);
                    };
                    let error =
                        |what: String| Error(format!("motion.shown.{name}[{i}].part: {what}"));
                    let drawn = part(wanted)
                        .ok_or_else(|| error(format!("the character has no part {wanted:?}")))?;
                    if drawn != slot && character.parts[drawn].instead_of != Some(slot) {
                        let what = format!("{wanted:?} does not stand instead of {name:?}");
                        return Err(error(what));
                    }
                    Ok(Some(drawn))
                });
                Ok((slot, drawn.collect::<Result<_, _>>()?))
            })
            .collect::<Result<_, _>>()?;

        let blurred = (blur.iter())
            .map(|(name, _)| {
                part(name).ok_or_else(|| wrong("blur", name, "the character has no such part"))
            })
            .collect::<Result<_, _>>()?;
        let order = (motion.order.iter().enumerate())
            .map(|(i, entry)| moves(&character, i, entry))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            moved_by,
            stretched_by,
            loose_bones,
            loose_parts,
            hem_by,
            shown,
            order,
            blurred,
            character,
            motion,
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
        pose.joints.clear();
        pose.joints
            .extend(pose.places.iter().map(|place| small(place.joint)));

        pose.points.clear();
        for part in 0..character.parts.len() {
            self.place_points(part, t, &pose.places, &mut pose.points);
        }

        pose.order.clear();
        let places = character.parts.iter().enumerate();
        let places = places.filter(|(_, part)| part.instead_of.is_none());
        pose.order.extend(places.map(|(i, _)| i as u32));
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
        for (slot, drawn) in self.replaced(t) {
            let at = pose.order.iter().position(|&p| p == slot as u32);
            let at = at.expect("every place is in the order, and once");
            match drawn {
                Some(part) => pose.order[at] = part as u32,
                None => _ = pose.order.remove(at),
            }
        }
    }

    /// The places where at `t` something else is drawn than the part itself, and what.
    fn replaced(&self, t: f64) -> impl Iterator<Item = (usize, Option<usize>)> {
        let lists = self.shown.iter().zip(&self.motion.shown);
        lists.filter_map(move |((slot, drawn), (_, entries))| {
            let entry = entries.partition_point(|entry| entry.ms <= t);
            let drawn = drawn[entry.checked_sub(1)?];
            (drawn != Some(*slot)).then_some((*slot, drawn))
        })
    }

    /// Whether a part is drawn at `t`.
    fn is_drawn(&self, part: usize, t: f64) -> bool {
        let slot = self.character.parts[part].instead_of.unwrap_or(part);
        let drawn = self.replaced(t).find(|&(other, _)| other == slot);
        drawn.map_or(slot == part, |(_, drawn)| drawn == Some(part))
    }

    /// Where the parts that are blurred at `ms` were shortly before.
    pub fn trail(&self, ms: f64, trail: &mut Trail) {
        trail.parts.clear();
        trail.points.clear();
        let ms = if ms.is_finite() { ms } else { 0.0 };
        if !self.motion.looped && ms >= self.motion.ms {
            return; // it stands still
        }
        let (_, t) = self.motion.time(ms);
        for (&part, track) in self.blurred.iter().zip(&self.motion.blur) {
            let [mut long] = self.motion.at(track, t);
            if !self.motion.looped {
                long = long.min(ms); // nothing was before its start
            }
            if long <= 0.0 || !self.is_drawn(part, t) {
                continue;
            }
            trail.parts.push(part as u32);
            for step in 1..=Trail::STEPS {
                let share = step as f64 / Trail::STEPS as f64;
                let (_, t) = self.motion.time(ms - long * share);
                self.place_bones(t, &mut trail.places);
                self.place_points(part, t, &trail.places, &mut trail.points);
            }
        }
    }

    /// The angles of the back and the front edge of a skirt at its waist, in degrees
    /// from hanging straight down; none for a part that is no skirt.
    pub fn skirt_edges(&self, part: usize, ms: f64) -> Option<[f64; 2]> {
        let Shape::Skirt(skirt) = &self.character.parts[part].shape else {
            return None;
        };
        let (_, t) = self.motion.time(ms);
        let mut places = Vec::new();
        self.place_bones(t, &mut places);
        let edges = self.edges(skirt, self.character.parts[part].bone, t, &places);
        Some(edges.map(f64::to_degrees))
    }

    /// The same in radians.
    fn edges(&self, skirt: &Skirt, bone: usize, t: f64, places: &[Place]) -> [f64; 2] {
        let by = self.stretch(bone, t);
        let waist = skirt.waist().map(|p| places[bone].of(stretched(p, by)));
        skirt.edges(waist, |thigh, p| places[thigh].of(p))
    }

    fn place_points(&self, part: usize, t: f64, places: &[Place], out: &mut Vec<[f32; 2]>) {
        let (number, part) = (part, &self.character.parts[part]);
        let first = places[part.bone];
        let points = (part.points.iter()).map(|p| [p[0] - part.joint[0], p[1] - part.joint[1]]);
        match &part.shape {
            Shape::Rigid => {
                let by = self.stretch(part.bone, t);
                let moved: Vec<_> = (self.loose_parts[number].iter())
                    .map(|&(track, own)| (self.loose(track, t), &part.loose[own].1))
                    .collect();
                out.extend(points.enumerate().map(|(i, mut p)| {
                    for ([x, y], shares) in &moved {
                        p = [p[0] + x * shares[i], p[1] + y * shares[i]];
                    }
                    small(first.of(stretched(p, by)))
                }));
            }
            Shape::Limb(bend) => {
                let bone = &self.character.bones[bend.bone];
                let second = places[bend.bone];
                let limb = Limb::new(first, second, bone.at, self.angle(bend.bone, t), bend);
                out.extend(points.map(|p| small(limb.of(p))));
            }
            Shape::Soft(soft) => {
                let mut angle = 0.0;
                let angles: Vec<f64> = (soft.bones.iter().enumerate())
                    .map(|(i, &bone)| {
                        if i > 0 {
                            angle += self.angle(bone, t).to_radians();
                        }
                        angle
                    })
                    .collect();
                out.extend(soft.points(&angles).map(|p| small(first.of(p))));
            }
            Shape::Skirt(skirt) => {
                let by = self.stretch(part.bone, t);
                let edges = self.edges(skirt, part.bone, t, places);
                let later = (self.hem_by[number])
                    .map_or([0.0; 2], |i| self.motion.at(&self.motion.hems[i], t));
                let hem = [0, 1].map(|end| edges[end] + later[end].to_radians());
                let of = |p| first.of(stretched(p, by));
                out.extend(skirt.points(of, edges, hem).map(small));
            }
        }
    }

    /// The angle of a bone against its parent, in degrees.
    fn angle(&self, bone: usize, t: f64) -> f64 {
        let moved =
            self.moved_by[bone].map_or(0.0, |i| self.motion.at(&self.motion.bones[i], t)[0]);
        self.character.bones[bone].angle + moved
    }

    /// How much longer the parts on a bone are.
    fn stretch(&self, bone: usize, t: f64) -> f64 {
        self.stretched_by[bone].map_or(1.0, |i| self.motion.at(&self.motion.stretch[i], t)[0])
    }

    /// How far what goes along with one of the motion's `loose` moves, in px.
    fn loose(&self, track: usize, t: f64) -> [f64; 2] {
        let units = self.motion.at(&self.motion.loose[track], t);
        units.map(|v| v * self.character.unit)
    }

    fn place_bones(&self, t: f64, places: &mut Vec<Place>) {
        places.clear();
        for (i, bone) in self.character.bones.iter().enumerate() {
            let (sin, cos) = self.angle(i, t).to_radians().sin_cos();
            let mut at = bone.at;
            for &(track, share) in &self.loose_bones[i] {
                let [x, y] = self.loose(track, t);
                at = [at[0] + x * share, at[1] + y * share];
            }
            let (parent, by) = match bone.parent {
                Some(parent) => (places[parent], self.stretch(parent, t)),
                None => (Place::ORIGIN, 1.0),
            };
            let (s, c) = parent.turn;
            places.push(Place {
                joint: parent.of(stretched(at, by)),
                turn: (s * cos + c * sin, c * cos - s * sin),
            });
        }
    }
}

/// A place in the space of a bone whose parts are so much longer, and as much narrower.
fn stretched([x, y]: [f64; 2], by: f64) -> [f64; 2] {
    [x / by, y * by]
}

fn wrong(field: &str, name: &str, what: &str) -> Error {
    Error(format!("motion.{field}.{name}: {what}"))
}

/// For each of `count` bones or parts, which of the tracks is about it. `find` gives
/// the number of the one that has the name, or what is wrong with it.
fn by<const N: usize>(
    tracks: &[Track<N>],
    field: &str,
    count: usize,
    find: impl Fn(&str) -> Result<usize, &'static str>,
) -> Result<Vec<Option<usize>>, Error> {
    let mut by = vec![None; count];
    for (i, (name, _)) in tracks.iter().enumerate() {
        by[find(name).map_err(|what| wrong(field, name, what))?] = Some(i);
    }
    Ok(by)
}

fn small(place: [f64; 2]) -> [f32; 2] {
    place.map(|v| v as f32)
}

fn moves(
    character: &Character,
    entry: usize,
    order: &Order,
) -> Result<Vec<(usize, usize, bool)>, Error> {
    let number = |i: usize, field: &str, name: &str| {
        let error = |what| Error(format!("motion.order[{entry}].moves[{i}].{field}: {what}"));
        let part = character.parts.iter().position(|p: &Part| p.name == name);
        let part = part.ok_or_else(|| error(format!("the character has no part {name:?}")))?;
        match character.parts[part].instead_of {
            Some(other) => {
                let other = &character.parts[other].name;
                Err(error(format!(
                    "{name:?} stands instead of {other:?}: name that one"
                )))
            }
            None => Ok(part),
        }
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
