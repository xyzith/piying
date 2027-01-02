//! Makes a motion that plays once from poses written by hand. Between them every number
//! goes on smoothly, and the legs follow from where hip and feet are.

use std::collections::{BTreeMap, BTreeSet};

use piying::{Character, Move, Pose, Puppet, Shape};

use crate::check::{self, GROUND};
use crate::legs::{self, Leg, Pair, SIDES};
use crate::numbers::{self, along, share};
use crate::poses::{Poses, Written};
use crate::text::{self, Track, key};
use crate::{Failure, quoted, round};

/// At most so many ms lie between two keys.
const EVERY: f64 = 8.0;
/// In lengths of the leg: a leg so much too short is only rounded.
const ROUNDED: f64 = 0.001;

/// The text of a motion that has passed the check. `motions`: those the poses name.
pub fn make(character: &Character, poses: &Poses, motions: &[Puppet]) -> Result<String, Failure> {
    let maker = Maker::new(character, poses, motions)?;
    check::passed(maker.motion()?, character, &maker.legs, Some(poses))
}

/// The numbers of a pose stand in one list, for all of them change in the same way:
/// how far the character has gone, how high the hip is, then the feet.
const X: usize = 0;
const HEIGHT: usize = 1;
/// For each foot where it is along the ground, how high its lowest point is, and its
/// angle from lying flat.
const FEET: [usize; 2] = [2, 5];
const LIFT: usize = 1;
const ANGLE: usize = 2;
/// For each bone its angle on top of the one at rest.
const BONES: usize = 8;

struct Maker<'a> {
    character: &'a Character,
    poses: &'a Poses,
    motions: &'a [Puppet],
    legs: [Leg; 2],
    /// What the lengths in the poses are measured in, in px.
    leg: f64,
    /// Names of everything of the character that is loose.
    loose: Vec<&'a str>,
    /// The numbers of the skirts.
    skirts: Vec<usize>,
    curves: Curves,
    /// What is drawn from each pose on.
    looks: Vec<Look>,
}

/// Which parts are drawn in another's place, and the moves that make the order.
#[derive(Clone, Default)]
struct Look {
    shown: BTreeMap<String, Option<String>>,
    order: Vec<Move>,
}

impl<'a> Maker<'a> {
    fn new(
        character: &'a Character,
        poses: &'a Poses,
        motions: &'a [Puppet],
    ) -> Result<Self, Failure> {
        let legs = legs::find(character)?;
        let of_bones = character.bones().iter().flat_map(|bone| &bone.loose);
        let of_parts = character.parts().iter().flat_map(|part| &part.loose);
        let mut loose: Vec<&str> = (of_bones.map(|(name, _)| name.as_str()))
            .chain(of_parts.map(|(name, _)| name.as_str()))
            .collect();
        loose.sort_unstable();
        loose.dedup();
        let parts = character.parts().iter().enumerate();
        let skirts = parts.filter(|(_, part)| matches!(part.shape, Shape::Skirt(_)));
        let mut maker = Self {
            leg: legs::size(&legs),
            skirts: skirts.map(|(i, _)| i).collect(),
            curves: Curves::default(),
            looks: Vec::new(),
            character,
            poses,
            motions,
            legs,
            loose,
        };
        let mut rows: Vec<Vec<f64>> = Vec::new();
        for (i, pose) in poses.poses.iter().enumerate() {
            rows.push(maker.row(&format!("poses[{i}]"), pose, rows.last())?);
            maker.looks.push(maker.look(i, pose, maker.looks.last())?);
        }
        let moved = |bone: usize| {
            let stretch = maker.stretch(bone);
            (rows.iter()).any(|row| row[BONES + bone] != 0.0 || row[stretch] != 1.0)
        };
        legs::hang_still(character, &maker.legs, moved)?;
        maker.curves = Curves::new(poses.poses.iter().map(|pose| pose.ms).collect(), rows);
        Ok(maker)
    }

    // Where in a row the numbers are.

    fn stretch(&self, bone: usize) -> usize {
        BONES + self.character.bones().len() + bone
    }

    fn loose(&self, name: usize) -> usize {
        self.stretch(self.character.bones().len()) + 2 * name
    }

    fn hem(&self, skirt: usize) -> usize {
        self.loose(self.loose.len()) + 2 * skirt
    }

    /// The numbers of a pose, with all that it leaves out.
    fn row(
        &self,
        field: &str,
        pose: &Written,
        before: Option<&Vec<f64>>,
    ) -> Result<Vec<f64>, Failure> {
        let character = self.character;
        let bones = character.bones();
        let x = pose.x.unwrap_or(before.map_or(0.0, |row| row[X]));
        let mut row = match pose.mix.is_empty() {
            true => self.at_rest(),
            false => self.mixed(pose),
        };
        row[X] = x;
        if let Some(height) = pose.height {
            row[HEIGHT] = height;
        }
        for (foot, written) in FEET.into_iter().zip(&pose.foot) {
            let Some(written) = written else {
                row[foot] += x;
                continue;
            };
            let slid = before.map_or(0.0, |row| row[foot]) + written.slide.unwrap_or(0.0);
            row[foot] = written.x.unwrap_or(slid);
            row[foot + LIFT] = written.lift;
            row[foot + ANGLE] = written.angle;
        }

        let above_head = |row: &[f64], head: usize| -> f64 {
            legs::above(bones, head).map(|i| row[BONES + i]).sum()
        };
        let head = bones.iter().position(|bone| bone.name == "head");
        let level = head.map(|head| row[BONES + head] + above_head(&row, head));
        let torso = legs::bone(character, "torso")?;
        if let Some(lean) = pose.lean {
            row[BONES + torso] = lean - bones[torso].angle;
        }
        if let Some(stretch) = pose.stretch {
            row[self.stretch(torso)] = stretch;
        }
        let mut own = vec![torso];
        own.extend(head);
        for (i, side) in SIDES.iter().enumerate() {
            let arm = legs::bone(character, &format!("arm_{side}"))?;
            let forearm = legs::hanging(character, &format!("forearm_{side}"), arm)?;
            if let Some(angle) = pose.arm[i] {
                row[BONES + arm] = angle - bones[arm].angle;
            }
            if let Some(bend) = pose.elbow[i] {
                row[BONES + forearm] = -bend - bones[forearm].angle;
            }
            own.extend([arm, forearm]);
            let leg = &self.legs[i];
            own.extend([leg.thigh, leg.shin, leg.foot]);
            own.extend(leg.sole);
        }
        for (name, angle) in &pose.bones {
            let problem = |what: &str| Failure(format!("{field}.bones.{name}: {what}"));
            let bone = bones.iter().position(|bone| bone.name == *name);
            let bone = bone.ok_or_else(|| problem("the character has no such bone"))?;
            if own.contains(&bone) {
                return Err(problem("the other fields of the pose move this bone"));
            }
            row[BONES + bone] = *angle;
        }
        for (name, angles) in &pose.soft {
            let chain = numbers::soft(character, &format!("{field}.soft.{name}"), name)?;
            let mut before = 0.0;
            for (i, &bone) in chain.iter().enumerate() {
                let angle = along(angles, share(i, chain));
                row[BONES + bone] = angle - before;
                before = angle;
            }
        }
        for (name, to) in &pose.loose {
            let i = self.loose.iter().position(|other| other == name);
            let i = i.ok_or_else(|| {
                let what = "nothing of the character goes by it";
                Failure(format!("{field}.loose.{name}: {what}"))
            })?;
            row[self.loose(i)..][..2].copy_from_slice(to);
        }
        for (name, turn) in &pose.hem {
            let skirt = numbers::skirt(character, &format!("{field}.hem.{name}"), name)?;
            let i = self.skirts.iter().position(|&other| other == skirt);
            let i = i.expect("every skirt is in the list");
            row[self.hem(i)..][..2].fill(*turn);
        }
        // Last, for it goes by all the bones the head hangs on.
        match (head, pose.head.or(level)) {
            (Some(head), Some(angle)) => row[BONES + head] = angle - above_head(&row, head),
            (None, Some(_)) => {
                let what = "the character has no bone \"head\"";
                return Err(Failure(format!("{field}.head: {what}")));
            }
            _ => {}
        }
        Ok(row)
    }

    fn at_rest(&self) -> Vec<f64> {
        let mut row = vec![0.0; self.hem(self.skirts.len())];
        row[HEIGHT] = -legs::hips(&self.legs) / self.leg;
        row[self.stretch(0)..self.loose(0)].fill(1.0);
        row
    }

    /// The feet are seen from the character, not from where it began.
    fn mixed(&self, written: &Written) -> Vec<f64> {
        let character = self.character;
        let bones = character.bones();
        let units = character.unit() / self.leg;
        let mut row = vec![0.0; self.hem(self.skirts.len())];
        let mut pose = Pose::default();
        for mixed in &written.mix {
            let puppet = &self.motions[mixed.motion];
            puppet.pose(mixed.ms, &mut pose);
            let mut one = self.at_rest();
            one[HEIGHT] = -(pose.root[1] + legs::hips(&self.legs)) / self.leg;
            let joint = |bone: usize| pose.joints[bone].map(f64::from);
            for (foot, leg) in FEET.into_iter().zip(&self.legs) {
                let ([x, y], tip) = (joint(leg.foot), joint(leg.sole[2]));
                let drawn = bones[leg.sole[2]].at;
                let angle = (tip[1] - y).atan2(tip[0] - x) - drawn[1].atan2(drawn[0]);
                let (rolled, [_, down]) = leg.roll.ankle(angle);
                one[foot] = (x - rolled) / self.leg;
                one[foot + LIFT] = -(pose.root[1] + y + down) / self.leg;
                one[foot + ANGLE] = half_turn((angle - leg.roll.flat).to_degrees());
            }
            let values = puppet.motion().values(mixed.ms);
            let bone = |name: &str| bones.iter().position(|bone| bone.name == name);
            for (name, angle) in values.bones {
                one[BONES + bone(name).expect("the motion fits")] = angle;
            }
            for (name, by) in values.stretch {
                one[self.stretch(bone(name).expect("the motion fits"))] = by;
            }
            for (i, name) in self.loose.iter().enumerate() {
                if let Some((_, to)) = values.loose.iter().find(|(other, _)| other == name) {
                    let to = to.map(|v| v * units);
                    one[self.loose(i)..][..2].copy_from_slice(&to);
                }
            }
            for (i, &skirt) in self.skirts.iter().enumerate() {
                let name = &character.parts()[skirt].name;
                if let Some((_, turn)) = values.hems.iter().find(|(other, _)| other == name) {
                    one[self.hem(i)..][..2].copy_from_slice(turn);
                }
            }
            let mut shares = vec![mixed.share; one.len()];
            let whole = one.clone();
            // Parts may share bones, such as one that stands instead of another.
            let mut done = vec![false; bones.len()];
            for part in character.parts() {
                let Shape::Soft(soft) = &part.shape else {
                    continue;
                };
                // The share changes along it, and with it how the stretches bend: what is
                // mixed is how far each has turned in all.
                let mut turned = 0.0;
                let mut before = 0.0;
                for (i, &bone) in soft.bones.iter().enumerate() {
                    turned += whole[BONES + bone];
                    if !done[bone] {
                        let share = along(&[mixed.share, mixed.tip], share(i, &soft.bones));
                        one[BONES + bone] = share * turned - before;
                        shares[BONES + bone] = 1.0;
                        done[bone] = true;
                    }
                    before += one[BONES + bone];
                }
            }
            for ((sum, one), share) in row.iter_mut().zip(one).zip(shares) {
                *sum += one * share;
            }
        }
        // 0.7 + 0.2 + 0.1 is not quite 1: what is the same in all of them stays so.
        row.iter().map(|&v| round(v, 9)).collect()
    }

    fn look(&self, i: usize, pose: &Written, before: Option<&Look>) -> Result<Look, Failure> {
        let most = pose.mix.iter().max_by(|a, b| a.share.total_cmp(&b.share));
        let mut look = match most {
            Some(mixed) => {
                let values = self.motions[mixed.motion].motion().values(mixed.ms);
                let shown = values.shown.into_iter();
                Look {
                    shown: shown
                        .map(|(slot, part)| (slot.into(), part.map(String::from)))
                        .collect(),
                    order: values.order.to_vec(),
                }
            }
            None => before.cloned().unwrap_or_default(),
        };
        let parts = self.character.parts();
        for (name, drawn) in &pose.shown {
            let field = format!("poses[{i}].shown.{name}");
            let slot = numbers::part(self.character, &field, name)?;
            if let Some(other) = parts[slot].instead_of {
                let other = &parts[other].name;
                let what = format!("it stands instead of {other:?}: name that one");
                return Err(Failure(format!("{field}: {what}")));
            }
            if let Some(drawn) = drawn {
                let part = numbers::part(self.character, &field, drawn)?;
                if part != slot && parts[part].instead_of != Some(slot) {
                    let what = format!("{drawn:?} does not stand instead of {name:?}");
                    return Err(Failure(format!("{field}: {what}")));
                }
            }
            look.shown.insert(name.clone(), drawn.clone());
        }
        Ok(look)
    }

    /// The numbers at a time, with what the soft parts do by themselves.
    fn at(&self, chains: &[&[usize]], ms: f64) -> Vec<f64> {
        let written = self.curves.at(ms);
        let mut row = written.clone();
        let bones = self.character.bones();
        // The motion it leads to knows nothing of what is still late at the end.
        let joins = (self.poses.poses.last()).is_some_and(|pose| pose.mix.len() == 1);
        for (late, chain) in self.poses.soft.iter().zip(chains) {
            let left = match joins && late.late > 0.0 {
                true => ((self.curves.end() - ms) / late.late).min(1.0),
                false => 1.0,
            };
            let fades = left * left * (3.0 - 2.0 * left);
            // How far the root has turned in all.
            let root = |row: &[f64]| -> f64 {
                let above = legs::above(bones, chain[0]).map(|bone| row[BONES + bone]);
                row[BONES + chain[0]] + above.sum::<f64>()
            };
            let now = root(&written);
            let mut before = 0.0;
            for (i, &bone) in chain.iter().enumerate() {
                let share = share(i, chain);
                let then = root(&self.curves.at((ms - late.late * share).max(0.0)));
                let behind = fades * along(&[1.0, late.more], share) * (then - now);
                row[BONES + bone] += behind - before;
                before = behind;
            }
        }
        row
    }

    fn motion(&self) -> Result<String, Failure> {
        let (character, bones) = (self.character, self.character.bones());
        let units = self.leg / character.unit();
        let mut chains: Vec<&[usize]> = Vec::new();
        for late in &self.poses.soft {
            let field = format!("soft.{}", late.part);
            let chain = numbers::soft(character, &field, &late.part)?;
            if let Some(&bone) = chain.iter().find(|bone| chains.concat().contains(bone)) {
                let name = &bones[bone].name;
                let why = format!("{field}: the tool moves the bone {name:?} already");
                return Err(why.into());
            }
            chains.push(chain);
        }
        let times = self.curves.times();
        let mut rows: Vec<Vec<f64>> = times.iter().map(|&ms| self.at(&chains, ms)).collect();
        self.reach(&times, &mut rows)?;

        // One track for each name, unless it stays as it is without.
        let track = |name: &str,
                     value: &str,
                     none: f64,
                     text: &dyn Fn(&[f64]) -> String,
                     at: usize,
                     count: usize| {
            let moves = rows
                .iter()
                .any(|row| row[at..at + count].iter().any(|&v| v != none));
            moves.then(|| {
                let keys = times.iter().zip(&rows);
                let keys = keys.map(|(&ms, row)| (ms, text(&row[at..at + count])));
                (name.to_string(), text::shorter(keys.collect(), value))
            })
        };
        let one = |places: i32| move |v: &[f64]| round(v[0], places).to_string();
        let two = |times: f64, places: i32| {
            move |v: &[f64]| format!("{:?}", [v[0], v[1]].map(|v| round(v * times, places)))
        };
        let named = bones.iter().enumerate();
        let angles = named
            .clone()
            .filter_map(|(i, bone)| track(&bone.name, "angle", 0.0, &one(3), BONES + i, 1));
        let stretch =
            named.filter_map(|(i, bone)| track(&bone.name, "by", 1.0, &one(5), self.stretch(i), 1));
        let loose = (self.loose.iter().enumerate())
            .filter_map(|(i, name)| track(name, "to", 0.0, &two(units, 5), self.loose(i), 2));
        let hems = self.skirts.iter().enumerate().filter_map(|(i, &skirt)| {
            let name = &character.parts()[skirt].name;
            track(name, "turn", 0.0, &two(1.0, 3), self.hem(i), 2)
        });
        let fields = [
            ("bones", angles.collect()),
            ("stretch", stretch.collect()),
            ("loose", loose.collect()),
            ("hems", hems.collect()),
            ("shown", self.shown()),
            ("blur", self.blur(&times, &rows)?),
        ];
        let root = times.iter().zip(&rows).map(|(&ms, row)| {
            let to = [row[X] * self.leg, self.root_y(row)].map(|v| round(v / character.unit(), 5));
            (ms, format!("{to:?}"))
        });
        let head = format!("\"ms\":{}{}", self.curves.end(), self.order());
        let root = text::shorter(root.collect(), "to");
        Ok(text::motion(&head, &root, &fields))
    }

    fn root_y(&self, row: &[f64]) -> f64 {
        -row[HEIGHT] * self.leg - legs::hips(&self.legs)
    }

    /// Writes the angles of the legs that reach the feet into the rows.
    fn reach(&self, times: &[f64], rows: &mut [Vec<f64>]) -> Result<(), Failure> {
        let bones = self.character.bones();
        let mut short = Vec::new();
        for ((side, leg), foot) in SIDES.iter().zip(&self.legs).zip(FEET) {
            let mut worst = (0.0, 0.0);
            let mut before = [0.0; 3];
            for (&ms, row) in times.iter().zip(rows.iter_mut()) {
                let angle = leg.roll.flat + row[foot + ANGLE].to_radians();
                let (rolled, [_, down]) = leg.roll.ankle(angle);
                let ankle = [
                    (row[foot] - row[X]) * self.leg + rolled - leg.hip[0],
                    -row[foot + LIFT] * self.leg - down - self.root_y(row) - leg.hip[1],
                ];
                let (stand, missing) = leg.reach_to(ankle, angle);
                if missing > worst.0 {
                    worst = (missing, ms);
                }
                let angles = leg.against_rest(stand);
                for (i, bone) in [leg.thigh, leg.shin, leg.foot].into_iter().enumerate() {
                    let angle = angles[i].to_degrees() - bones[bone].angle;
                    // The short way round from the key before.
                    before[i] += half_turn(angle - before[i]);
                    row[BONES + bone] = before[i];
                }
            }
            let (missing, ms) = worst;
            if missing > self.leg * ROUNDED {
                short.push(format!(
                    "{side} foot at {} ms: the leg is {} px too short to reach its place",
                    round(ms, 0),
                    round(missing, 1),
                ));
            }
        }
        if short.is_empty() {
            Ok(())
        } else {
            Err(short.join("\n").into())
        }
    }

    /// What is smeared. A foot is sharp on the ground; once it has left, only the way
    /// since then is smeared.
    fn blur(&self, times: &[f64], rows: &[Vec<f64>]) -> Result<Vec<Track>, Failure> {
        let Some(blur) = &self.poses.blur else {
            return Ok(Vec::new());
        };
        blur.tracks(self.character, &self.legs, |leg| {
            let mut left = f64::NEG_INFINITY;
            let keys = times.iter().zip(rows).map(|(&ms, row)| {
                if row[FEET[leg] + LIFT] <= GROUND {
                    left = ms;
                }
                (ms, round(blur.long.min(ms - left), 3).to_string())
            });
            text::shorter(keys.collect(), "long")
        })
    }

    fn shown(&self) -> Vec<Track> {
        let slots: BTreeSet<&String> = (self.looks.iter())
            .flat_map(|look| look.shown.keys())
            .collect();
        let track = |slot: &String| {
            let itself = Some(slot.clone());
            let mut before = &itself;
            let mut keys = Vec::new();
            for (look, pose) in self.looks.iter().zip(&self.poses.poses) {
                let drawn = look.shown.get(slot).unwrap_or(&itself);
                if drawn != before {
                    let name = drawn.as_deref().map_or("null".into(), quoted);
                    keys.push(key(pose.ms, "part", name));
                    before = drawn;
                }
            }
            (slot.clone(), keys)
        };
        let tracks = slots.into_iter().map(track);
        tracks.filter(|(_, keys)| !keys.is_empty()).collect()
    }

    /// The field with the order of the parts, if it is ever another one than the
    /// character's.
    fn order(&self) -> String {
        let mut before: &[Move] = &[];
        let mut entries = Vec::new();
        for (look, pose) in self.looks.iter().zip(&self.poses.poses) {
            if look.order == before {
                continue;
            }
            before = &look.order;
            let moves = before.iter().map(|one| {
                let side = if one.over { "over" } else { "under" };
                let [part, beside] = [&one.part, &one.beside].map(|name| quoted(name));
                format!(r#"{{"part":{part},"{side}":{beside}}}"#)
            });
            let moves: Vec<String> = moves.collect();
            entries.push(key(pose.ms, "moves", format_args!("[{}]", moves.join(","))));
        }
        match entries.is_empty() {
            true => String::new(),
            false => format!(",\n\"order\":[{}]", entries.join(",")),
        }
    }
}

/// The same angle in degrees, at most half a turn either way.
fn half_turn(angle: f64) -> f64 {
    angle - 360.0 * (angle / 360.0).round()
}

/// Numbers that go smoothly through those of the poses, and never beyond them: what is
/// the same in two poses stands still between them.
#[derive(Default)]
struct Curves {
    times: Vec<f64>,
    rows: Vec<Vec<f64>>,
    /// For each way from one pose to the next and each number, how fast it changes at
    /// the start and at the end, per ms.
    speeds: Vec<Vec<Pair>>,
}

impl Curves {
    fn new(times: Vec<f64>, rows: Vec<Vec<f64>>) -> Self {
        let ways = times.len() - 1;
        let mut speeds = vec![vec![[0.0; 2]; rows[0].len()]; ways];
        for n in 0..rows[0].len() {
            let long: Vec<f64> = times.windows(2).map(|t| t[1] - t[0]).collect();
            let even: Vec<f64> = (0..ways)
                .map(|i| (rows[i + 1][n] - rows[i][n]) / long[i])
                .collect();
            let is_lift = FEET.iter().any(|foot| foot + LIFT == n);
            for (i, row) in rows.iter().enumerate() {
                let (before, after) = (i.checked_sub(1), (i < ways).then_some(i));
                let mut speed = match (before, after) {
                    // Where it turns back it stands still for a moment.
                    (Some(a), Some(b)) if even[a] * even[b] <= 0.0 => [0.0; 2],
                    (Some(a), Some(b)) => {
                        let [x, y] = [2.0 * long[b] + long[a], long[b] + 2.0 * long[a]];
                        [(x + y) / (x / even[a] + y / even[b]); 2]
                    }
                    // A foot that leaves or lands here stood before, or stands from now on.
                    (Some(i), None) | (None, Some(i))
                        if FEET.contains(&n)
                            && row[n + LIFT] <= GROUND
                            && rows[i][n + LIFT].max(rows[i + 1][n + LIFT]) > GROUND =>
                    {
                        [0.0; 2]
                    }
                    (Some(i), None) | (None, Some(i)) => [even[i]; 2],
                    (None, None) => [0.0; 2],
                };
                // A foot comes down and leaves at once, or it would slide on the ground.
                if is_lift && row[n] <= GROUND {
                    speed = [before, after].map(|way| way.map_or(0.0, |way| even[way]));
                }
                if let Some(before) = before {
                    speeds[before][n][1] = speed[0];
                }
                if let Some(after) = after {
                    speeds[after][n][0] = speed[1];
                }
            }
        }
        Self {
            times,
            rows,
            speeds,
        }
    }

    fn end(&self) -> f64 {
        self.times[self.times.len() - 1]
    }

    /// Those of the poses, and enough between them.
    fn times(&self) -> Vec<f64> {
        let mut times = vec![0.0];
        for pair in self.times.windows(2) {
            let count = ((pair[1] - pair[0]) / EVERY).ceil();
            let between = (1..count as usize)
                .map(|i| round(pair[0] + (pair[1] - pair[0]) * i as f64 / count, 3));
            times.extend(between.filter(|ms| (pair[0]..pair[1]).contains(ms)));
            times.push(pair[1]);
        }
        times.dedup();
        times
    }

    fn at(&self, ms: f64) -> Vec<f64> {
        let way = self.times.partition_point(|&t| t <= ms);
        let way = way.clamp(1, self.speeds.len()) - 1;
        let long = self.times[way + 1] - self.times[way];
        let t = ((ms - self.times[way]) / long).clamp(0.0, 1.0);
        let pairs = self.rows[way].iter().zip(&self.rows[way + 1]);
        (pairs.zip(&self.speeds[way]))
            .map(|((from, to), speeds)| {
                let [leaves, arrives] = speeds.map(|speed| speed * long);
                let way = to - from;
                let bend = leaves + arrives - 2.0 * way;
                from + t * (leaves + t * (3.0 * way - 2.0 * leaves - arrives + t * bend))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use piying::Motion;

    use super::*;
    use crate::gait::{
        self,
        tests::{RUN, SHOE, text},
    };
    use crate::numbers::Numbers;

    /// Another picture of the tail.
    const CURLED: &str = r#",{"name":"curled","instead_of":"tail","picture":"p",
            "bones":["tail_1","tail_2","tail_3"],
            "joint":[60,5],"tip":[0,5],"points":[60,0,60,10,0,5],"triangles":[0,1,2]}"#;

    /// A character with a tail, a second body and `more` parts, and its run.
    fn runner(more: &str) -> (Character, Puppet) {
        let character = text(SHOE)
            .replacen(
                r#""bones":["#,
                r#""bones":[{"name":"tail_1","at":[-5,-90]},
                {"name":"tail_2","parent":"tail_1","at":[-20,0]},
                {"name":"tail_3","parent":"tail_2","at":[-20,0]},"#,
                1,
            )
            .replace(
                r#""parts":["#,
                r#""parts":[{"name":"tail","picture":"p","bones":["tail_1","tail_2","tail_3"],
                "joint":[60,5],"tip":[0,5],"points":[60,0,60,10,0,5],"triangles":[0,1,2]},
                {"name":"other","instead_of":"p","picture":"p","bones":["torso"],
                "joint":[0,0],"points":[0,0,9,0,0,9],"triangles":[0,1,2]},"#,
            );
        let character = format!("{}{more}]}}", character.strip_suffix("]}").unwrap());
        let character = Character::parse(&character).unwrap();
        let numbers = RUN.trim_end().strip_suffix('}').unwrap();
        let soft = r#","soft":{"tail":{"hang":[3,5],"swing":[9,24],"late":[0,150]}}}"#;
        let numbers = Numbers::parse(&format!("{numbers}{soft}")).unwrap();
        let run = Motion::parse(&gait::make(&character, &numbers).unwrap()).unwrap();
        let run = Puppet::new(character.clone(), run).unwrap();
        (character, run)
    }

    fn made(poses: &str) -> Result<Puppet, String> {
        made_of(runner(""), poses)
    }

    fn made_of((character, run): (Character, Puppet), poses: &str) -> Result<Puppet, String> {
        let poses = format!(r#"{{"motions":{{"run":"run.json"}},"poses":[{poses}]}}"#);
        let poses = Poses::parse(&poses).unwrap();
        let text = make(&character, &poses, &[run]).map_err(|Failure(why)| why)?;
        Ok(Puppet::new(character, Motion::parse(&text).unwrap()).unwrap())
    }

    #[test]
    fn shares_that_are_not_quite_1_leave_alone_what_does_not_move() {
        for shares in [[0.7, 0.2, 0.1], [0.6, 0.3, 0.1], [0.333, 0.333, 0.333]] {
            let mix = shares.map(|share| format!(r#"{{"motion":"run","ms":0,"share":{share}}}"#));
            let mix = format!(r#""mix":[{}]"#, mix.join(","));
            let puppet = made(&format!(r#"{{"ms":0,{mix}}},{{"ms":90,{mix}}}"#)).unwrap();
            assert_eq!(puppet.motion().values(0.0).stretch, []);
        }
    }

    #[test]
    fn a_tail_that_stands_instead_of_another_changes_no_mix() {
        let mix = r#""mix":[{"motion":"run","ms":0,"share":0.5,"tip":0.8},
            {"motion":"run","ms":200,"share":0.5,"tip":0.2}]"#;
        let poses = format!(r#"{{"ms":0,{mix}}},{{"ms":90,{mix}}}"#);
        let [one, two] = ["", CURLED].map(|more| {
            let puppet = made_of(runner(more), &poses).unwrap();
            format!("{:?}", puppet.motion().values(0.0).bones)
        });
        assert!(one.contains("tail_3"));
        assert_eq!(one, two);
    }

    const STAND: &str = r#""height":0.9,"foot":{"near":{"x":0.1},"far":{"x":-0.1}}"#;
    const IN_THE_AIR: &str =
        r#""height":0.9,"foot":{"near":{"x":0.1,"lift":0.1},"far":{"x":-0.1,"lift":0.1}}"#;

    #[test]
    fn a_moment_of_another_motion_looks_the_same() {
        let (_, run) = runner("");
        // One foot on the ground, both in the air, and just before the round is over.
        for ms in [100.0, 290.0, 635.0] {
            let mix = format!(r#""mix":[{{"motion":"run","ms":{ms}}}]"#);
            let puppet = made(&format!(r#"{{"ms":0,{mix}}},{{"ms":20,{mix}}}"#)).unwrap();
            let (mut is, mut be) = (Pose::default(), Pose::default());
            puppet.pose(0.0, &mut is);
            run.pose(ms, &mut be);
            assert_eq!(is.order, be.order);
            assert!((is.root[1] - be.root[1]).abs() < 0.01);
            let pairs = is.points.as_flattened().iter();
            for (a, b) in pairs.zip(be.points.as_flattened()) {
                assert!((a - b).abs() < 0.1, "{a}, not {b}, at {ms} ms");
            }
        }
    }

    #[test]
    fn between_two_poses_it_goes_smoothly_and_never_beyond() {
        let values = [0.0, 0.0, 4.0, 5.0, 2.0, 2.0];
        let row = |v: f64| {
            let mut row = vec![0.0; BONES];
            row[HEIGHT] = v;
            row
        };
        let times = vec![0.0, 50.0, 100.0, 200.0, 260.0, 300.0];
        let curves = Curves::new(times.clone(), values.map(row).into());
        assert_eq!(curves.at(30.0)[HEIGHT], 0.0);
        assert_eq!(curves.at(280.0)[HEIGHT], 2.0);
        for (i, pair) in times.windows(2).enumerate() {
            assert!((curves.at(pair[0])[HEIGHT] - values[i]).abs() < 1e-9);
            let mut before = values[i];
            for ms in pair[0] as usize..=pair[1] as usize {
                let now = curves.at(ms as f64)[HEIGHT];
                let way = (values[i + 1] - values[i]).signum();
                assert!((now - before) * way >= -1e-9, "{ms} ms");
                // No corner: it never leaps.
                assert!((now - before).abs() < 0.2, "{ms} ms");
                before = now;
            }
        }
        let keys = curves.times();
        assert!(
            keys.windows(2)
                .all(|k| (0.0..=EVERY).contains(&(k[1] - k[0])))
        );
        assert!(times.iter().all(|ms| keys.contains(ms)));
    }

    #[test]
    fn another_part_is_drawn_from_its_pose_on() {
        let puppet = made(&format!(
            r#"{{"ms":0,{STAND}}},{{"ms":50,{STAND},"shown":{{"p":"other","tail":null}}}},
            {{"ms":90,{STAND}}}"#
        ))
        .unwrap();
        let mut pose = Pose::default();
        // The numbers are those of the character: tail, other, p.
        for (ms, order) in [(49.0, vec![0, 2]), (50.0, vec![1]), (90.0, vec![1])] {
            puppet.pose(ms, &mut pose);
            assert_eq!(pose.order, order, "{ms} ms");
        }
    }

    #[test]
    fn what_the_character_does_not_have_is_an_error() {
        for (field, message) in [
            (
                r#""bones":{"wing":3}"#,
                "bones.wing: the character has no such bone",
            ),
            (
                r#""bones":{"shin_near":3}"#,
                "bones.shin_near: the other fields of the pose move this bone",
            ),
            (
                r#""loose":{"hood":[0,0]}"#,
                "loose.hood: nothing of the character goes by it",
            ),
            (
                r#""shown":{"other":null}"#,
                "shown.other: it stands instead of \"p\": name that one",
            ),
            (
                r#""shown":{"p":"tail"}"#,
                "shown.p: \"tail\" does not stand instead of \"p\"",
            ),
        ] {
            let why = made(&format!(r#"{{"ms":0,{STAND},{field}}},{{"ms":9,{STAND}}}"#));
            assert_eq!(why.err().unwrap(), format!("poses[0].{message}"));
        }
        for name in ["soft", "hem"] {
            let value = if name == "soft" { "[1]" } else { "1" };
            let field = format!(r#""{name}":{{"p":{value}}}"#);
            let why = made(&format!(r#"{{"ms":0,{STAND},{field}}},{{"ms":9,{STAND}}}"#));
            let why = why.err().unwrap();
            assert!(why.starts_with(&format!("poses[0].{name}.p: ")), "{why}");
        }
    }

    #[test]
    fn a_tail_is_late_only_once() {
        let (character, run) = runner(CURLED);
        let late = r#"{"late":80,"more":1.2}"#;
        let poses = format!(
            r#"{{"motions":{{"run":"r"}},"poses":[{{"ms":0,{STAND}}},{{"ms":90,{STAND}}}],
            "soft":{{"tail":{late},"curled":{late}}}}}"#
        );
        let why = make(&character, &Poses::parse(&poses).unwrap(), &[run]);
        let moved = r#"the tool moves the bone "tail_1" already"#;
        assert!(why.err().unwrap().0.ends_with(moved));
    }

    #[test]
    fn a_late_tail_joins_the_motion_it_leads_to() {
        let made = |late: u32, last: &str| {
            let (character, run) = runner("");
            let poses = format!(
                r#"{{"motions":{{"run":"r"}},"soft":{{"tail":{{"late":{late},"more":1.3}}}},
                "poses":[{{"ms":0,{STAND}}},{{"ms":150,{IN_THE_AIR},"soft":{{"tail":[10,20]}}}},
                {{"ms":300,{last}}}]}}"#
            );
            let poses = Poses::parse(&poses).unwrap();
            let text = make(&character, &poses, &[run]).map_err(|Failure(why)| why);
            Puppet::new(character, Motion::parse(&text.unwrap()).unwrap()).unwrap()
        };
        let tail = |puppet: &Puppet, ms: f64| {
            let bones = puppet.motion().values(ms).bones;
            ["tail_1", "tail_2", "tail_3"].map(|name| {
                let found = bones.iter().find(|(bone, _)| *bone == name);
                found.map_or(0.0, |(_, angle)| *angle)
            })
        };
        let (_, run) = runner("");
        for ms in [0.0, 100.0, 250.0] {
            let last = format!(r#""mix":[{{"motion":"run","ms":{ms}}}]"#);
            let start = made(150, &last);
            let (is, be) = (tail(&start, 300.0), tail(&run, ms));
            for (a, b) in is.iter().zip(be) {
                assert!((a - b).abs() < 0.01, "{is:?}, not {be:?}, at {ms} ms");
            }
            // Until then it is late.
            let at_once = made(0, &last);
            assert!((tail(&start, 150.0)[2] - tail(&at_once, 150.0)[2]).abs() > 1.0);
        }
        // Where nothing follows it goes on by itself.
        let stop = tail(&made(150, STAND), 300.0);
        assert!(stop[2].abs() > 1.0, "{stop:?}");
    }

    #[test]
    fn a_foot_leaves_the_first_pose_and_lands_in_the_last_without_sliding() {
        let stand = |ms: u32, far: f64| {
            format!(
                r#"{{"ms":{ms},"height":0.9,"foot":{{"near":{{"x":0.1}},"far":{{"x":{far}}}}}}}"#
            )
        };
        let lifted = |ms: u32, far: f64| {
            let foot = format!(r#"{{"near":{{"x":0.1}},"far":{{"x":{far},"lift":0.05}}}}"#);
            format!(r#"{{"ms":{ms},"height":0.9,"foot":{foot}}}"#)
        };
        for way in [0.3, 0.5] {
            let [from, to] = [-way / 2.0, way / 2.0];
            for poses in [
                [stand(0, from), lifted(200, to)],
                [lifted(0, from), stand(200, to)],
            ] {
                assert_eq!(made(&poses.join(",")).map(|_| ()), Ok(()), "{poses:?}");
            }
        }
    }

    #[test]
    fn a_foot_out_of_reach_is_an_error() {
        let far = r#""height":0.9,"foot":{"near":{"x":0.9},"far":{"x":-0.1}}"#;
        let why = made(&format!(r#"{{"ms":0,{far}}},{{"ms":90,{far}}}"#));
        let why = why.err().unwrap();
        let px = why
            .strip_prefix("near foot at 0 ms: the leg is ")
            .and_then(|rest| rest.strip_suffix(" px too short to reach its place"))
            .unwrap_or_else(|| panic!("{why}"));
        // 90 px along and 90 down, less what the foot itself takes, with a leg of 90.
        let px: f64 = px.parse().unwrap();
        assert!((20.0..45.0).contains(&px), "{px}");
    }

    #[test]
    fn a_foot_slides_as_far_as_written_there_and_back() {
        let to = |ms: u32, near: &str| {
            let feet = format!(r#""near":{{{near}}},"far":{{"x":0}}"#);
            format!(r#"{{"ms":{ms},"height":0.9,"foot":{{{feet}}}}}"#)
        };
        let made = |second: &str, third: &str| {
            let poses = [to(0, r#""x":0.1"#), to(80, second), to(160, third)];
            made(&poses.join(",")).map(|_| ())
        };
        assert_eq!(made(r#""slide":0.1"#, r#""slide":-0.1"#), Ok(()));
        // Standing it may not go anywhere, in the air it may.
        let slides = made(r#""x":0.2"#, r#""x":0.1"#).unwrap_err();
        let lines: Vec<&str> = slides.lines().collect();
        assert!(
            lines[0].starts_with("near foot from 0 to 80 ms: slides "),
            "{slides}"
        );
        assert!(
            lines[1].starts_with("near foot from 80 to 160 ms: slides -"),
            "{slides}"
        );
        assert_eq!(made(r#""x":0.15,"lift":0.1"#, r#""x":0.2"#), Ok(()));
    }
}
