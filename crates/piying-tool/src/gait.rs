//! Makes a run or a walk. First where each foot is, then the angles of the leg
//! that reach it, so a foot on the ground cannot slide.

use std::f64::consts::TAU;

use piying::{Character, Motion, Puppet};

use crate::legs::{self, Leg, Pair, SIDES, Stand, length, turn};
use crate::numbers::{self, Follow, Numbers, along, share};
use crate::text::{self, Track, key};
use crate::{Failure, check, round};

/// How many keys a round has, besides those where a foot lands or leaves.
const KEYS: usize = 64;
/// A foot in the air is lifted at least so high, in lengths of the leg: at once,
/// or the toes would skim the ground.
const CLEAR: f64 = 0.03;
/// When in the time on the ground the foot lies flat, and when it rises again.
const FLAT: [f64; 2] = [0.16, 0.55];
/// When in the time in the air the knee bends most, the foot is as drawn, and the
/// thigh is highest.
const BENT: f64 = 0.38;
const LEVEL: f64 = 0.5;
const RAISED: f64 = 0.62;
/// For how much of the time in the air a foot still has some of the speed it had on
/// the ground, or already has it.
const MATCHED: f64 = 0.5;

/// The text of a motion that has passed the check.
pub fn make(character: &Character, numbers: &Numbers) -> Result<String, Failure> {
    let gait = Gait::new(character, numbers)?;
    check::passed(gait.motion()?, character, &gait.legs, None)
}

/// An angle over the round, from 0 to 1.
type Angle<'a> = Box<dyn Fn(f64) -> f64 + 'a>;

struct Gait<'a> {
    character: &'a Character,
    numbers: &'a Numbers,
    legs: [Leg; 2],
    /// What the lengths in the numbers are measured in, in px.
    leg: f64,
    /// Angles over the round for the bones that are not the legs', in degrees on top
    /// of those at rest.
    others: Vec<(usize, Angle<'a>)>,
}

impl<'a> Gait<'a> {
    fn new(character: &'a Character, numbers: &'a Numbers) -> Result<Self, Failure> {
        let legs = legs::find(character)?;
        let leg = legs::size(&legs);
        let mut gait = Self {
            character,
            numbers,
            legs,
            leg,
            others: Vec::new(),
        };
        gait.add_others()?;
        let moves = |bone: usize| gait.others.iter().any(|(moved, _)| *moved == bone);
        legs::hang_still(character, &gait.legs, moves)?;
        Ok(gait)
    }

    /// Torso, head, arms and what follows.
    fn add_others(&mut self) -> Result<(), Failure> {
        let (character, n) = (self.character, self.numbers);
        let bones = character.bones();
        let torso = legs::bone(character, "torso")?;
        // It leans furthest a little after the body was lowest.
        let torso_rest = bones[torso].angle;
        let lean = move |p: f64| n.lean - n.sway * rise(n, p - 0.05) - torso_rest;
        // It swings out as the body comes down, and back as it goes up.
        let swing_out =
            move |follow: &Follow, p: f64| -follow.swing * rise(n, p - follow.late / n.ms);
        self.others.push((torso, Box::new(lean)));
        if let Some(head) = bones.iter().position(|b| b.name == "head")
            && legs::above(bones, head).any(|i| i == torso)
        {
            // Level, whatever the bones do that it hangs on.
            let is_above = |f: &&Follow| legs::above(bones, head).any(|i| bones[i].name == f.bone);
            let necks: Vec<&Follow> = n.follow.iter().filter(is_above).collect();
            let level = move |p| -lean(p) - necks.iter().map(|f| swing_out(f, p)).sum::<f64>();
            self.others.push((head, Box::new(level)));
        }
        for (side, later) in SIDES.iter().zip([0.0, 0.5]) {
            let arm = legs::bone(character, &format!("arm_{side}"))?;
            let forearm = legs::hanging(character, &format!("forearm_{side}"), arm)?;
            let swing = move |p: f64| arm_back(n, p + later);
            let [arm_rest, forearm_rest] = [arm, forearm].map(|i| bones[i].angle);
            let upper = move |p| n.arm_swing * swing(p) - arm_rest;
            // The forearm a little later.
            let lower = move |p| n.elbow_swing * swing(p - 0.06) - n.elbow_bend - forearm_rest;
            self.others.push((arm, Box::new(upper)));
            self.others.push((forearm, Box::new(lower)));
        }
        for soft in &n.soft {
            let field = format!("soft.{}", soft.part);
            let chain = numbers::soft(character, &field, &soft.part)?;
            // The whole angle at each bone; it hangs on the one before.
            let angle = move |i: usize, p: f64| {
                let share = share(i, chain);
                let [hang, swing, late] =
                    [soft.hang, soft.swing, soft.late].map(|ends| along(&ends, share));
                hang - swing * rise(n, p - late / n.ms)
            };
            for (i, &bone) in chain.iter().enumerate() {
                if self.is_moved(bone) {
                    let name = &bones[bone].name;
                    let why = format!("{field}: the tool moves the bone {name:?} already");
                    return Err(why.into());
                }
                let before = move |p| if i == 0 { 0.0 } else { angle(i - 1, p) };
                self.others
                    .push((bone, Box::new(move |p| angle(i, p) - before(p))));
            }
        }
        for follow in &n.follow {
            let problem = |what: &str| Failure::from(format!("follow.{}: {what}", follow.bone));
            let bone = bones.iter().position(|b| b.name == follow.bone);
            let bone = bone.ok_or_else(|| problem("the character has no such bone"))?;
            if self.is_moved(bone) {
                return Err(problem("the tool moves this bone already"));
            }
            self.others
                .push((bone, Box::new(move |p| swing_out(follow, p))));
        }
        Ok(())
    }

    /// Whether a bone has its angles already.
    fn is_moved(&self, bone: usize) -> bool {
        let of_leg = |leg: &Leg| [leg.thigh, leg.shin, leg.foot].contains(&bone);
        self.legs.iter().any(of_leg) || self.others.iter().any(|(i, _)| *i == bone)
    }

    /// How far a hip is above the ground, in px.
    fn height(&self, leg: &Leg, p: f64) -> f64 {
        -(self.root_y(p) + leg.hip[1])
    }

    fn root_y(&self, p: f64) -> f64 {
        let n = self.numbers;
        -(n.height + n.bounce / 2.0 * rise(n, p)) * self.leg - legs::hips(&self.legs)
    }

    /// The foot on the ground, `p` rounds after it landed: the way from the hip to
    /// the ankle, and its angle.
    fn on_ground(&self, leg: &Leg, p: f64) -> (Pair, f64) {
        let n = self.numbers;
        let q = p / n.ground;
        let [flat, rising] = FLAT;
        let mut angle = leg.roll.flat;
        if q < flat {
            angle -= n.land.to_radians() * (1.0 - q / flat).powi(2);
        } else if q > rising {
            angle += n.leave.to_radians() * ((q - rising) / (1.0 - rising)).powi(2);
        }
        // Flat on the ground the ankle is there.
        let ankle = (n.step * n.ground + n.ahead) * self.leg;
        let (rolled, [_, down]) = leg.roll.ankle(angle);
        let hip = 2.0 * n.step * p * self.leg;
        ([ankle + rolled - hip, self.height(leg, p) - down], angle)
    }

    /// The leg `p` rounds after its foot landed, and how many px it is too short.
    fn stand(&self, leg: &Leg, p: f64) -> (Stand, f64) {
        let n = self.numbers;
        let on_ground = |p: f64| {
            let (ankle, foot) = self.on_ground(leg, p);
            leg.reach_to(ankle, foot)
        };
        if p <= n.ground + 1e-9 {
            return on_ground(p);
        }
        // In the air the angles go from those at the end of the time on the ground to
        // those at its start, by way of what the numbers ask for.
        let air = 1.0 - n.ground;
        let u = (p - n.ground) / air;
        let (leaves, lands) = (on_ground(n.ground).0, on_ground(0.0).0);
        let middle = [
            (RAISED, -n.knee_lift.to_radians()),
            (BENT, n.knee_bend.to_radians()),
            (LEVEL, 0.0),
        ];
        let [thigh, shin, foot]: Stand = std::array::from_fn(|i| {
            let (at, value) = middle[i];
            if u < at {
                ease(u / at, leaves[i], value)
            } else {
                ease((u - at) / (1.0 - at), value, lands[i])
            }
        });
        let [upper, lower] = [leg.knee, leg.ankle].map(|bone| [0.0, length(bone)]);
        let [upper, lower] = [turn(upper, thigh), turn(lower, thigh + shin)];
        let mut ankle = [upper[0] + lower[0], upper[1] + lower[1]];
        let mut angle = thigh + shin + foot;
        // So far the foot would stop against the hip at both ends. It has to leave and
        // arrive as fast as it is on the ground. That is put right here and not in the
        // angles, for those of a leg that is nearly straight may be as fast as they like.
        const NEAR: f64 = 1e-4;
        let speed = |from: f64, to: f64| {
            let [(a, a_angle), (b, b_angle)] = [from, to].map(|p| self.on_ground(leg, p));
            [b[0] - a[0], b[1] - a[1], b_angle - a_angle].map(|way| way / NEAR * air)
        };
        for (speed, t) in [
            (speed(n.ground - NEAR, n.ground), u),
            (speed(0.0, NEAR).map(|v| -v), 1.0 - u),
        ] {
            let way = t * (1.0 - (t / MATCHED).min(1.0)).powi(2);
            ankle[0] += speed[0] * way;
            ankle[1] += speed[1] * way;
            angle += speed[2] * way;
        }
        let clear = CLEAR * (1.0 - (2.0 * u - 1.0).powi(4)) * self.leg;
        let most = self.height(leg, p) - clear - leg.roll.on(angle).1[1];
        ankle[1] = ankle[1].min(most);
        (leg.reach_to(ankle, angle).0, 0.0)
    }

    /// When the keys are, in rounds.
    fn times(&self) -> Vec<f64> {
        let ground = self.numbers.ground;
        let events = [0.0, ground, 0.5, (ground + 0.5) % 1.0];
        let mut times: Vec<f64> = (0..KEYS).map(|i| i as f64 / KEYS as f64).collect();
        // Also over the seam.
        let near = |a: f64, b: f64| {
            let apart = (a - b).abs();
            apart.min(1.0 - apart) < 0.25 / KEYS as f64
        };
        times.retain(|&t| !events.iter().any(|&e| near(e, t)));
        for event in events {
            if !times.iter().any(|&t| near(t, event)) {
                times.push(event);
            }
        }
        times.sort_by(f64::total_cmp);
        times
    }

    fn motion(&self) -> Result<String, Failure> {
        let (n, bones) = (self.numbers, self.character.bones());
        let unit = self.character.unit();
        let times = self.times();
        let ms = |p: f64| round(p * n.ms, 3);
        let travel = 2.0 * n.step * self.leg / unit;

        let mut moved: Vec<(usize, Vec<f64>)> = Vec::new();
        for (bone, angle) in &self.others {
            moved.push((*bone, times.iter().map(|&p| angle(p)).collect()));
        }
        let mut short = Vec::new();
        for ((side, leg), later) in SIDES.iter().zip(&self.legs).zip([0.0, 0.5]) {
            let mut worst = (0.0, 0.0);
            let mut angles: [Vec<f64>; 3] = Default::default();
            for &p in &times {
                let since = (p + later) % 1.0;
                // The body is at the same height half a round later.
                let (stand, missing) = self.stand(leg, since);
                if missing > worst.0 {
                    worst = (missing, p);
                }
                for (angles, angle) in angles.iter_mut().zip(leg.against_rest(stand)) {
                    angles.push(angle.to_degrees());
                }
            }
            if worst.0 > 0.0 {
                short.push(format!(
                    "{side} foot at {} ms: the leg is {} px too short to reach the ground",
                    round(ms(worst.1), 0),
                    round(worst.0, 1).max(0.1),
                ));
            }
            for (bone, mut angles) in [leg.thigh, leg.shin, leg.foot].into_iter().zip(angles) {
                angles.iter_mut().for_each(|a| *a -= bones[bone].angle);
                moved.push((bone, angles));
            }
        }
        if !short.is_empty() {
            return Err(short.join("\n").into());
        }

        let root: Vec<String> = (times.iter())
            .map(|&p| {
                let to = [travel * p, self.root_y(p) / unit].map(|v| round(v, 5));
                key(ms(p), "to", format_args!("{to:?}"))
            })
            .collect();
        let angles = moved.iter().map(|(bone, angles)| {
            let mut before = 0.0;
            let keys = (times.iter().zip(angles)).map(|(&p, angle)| {
                // The short way round from the key before.
                before = angle - 360.0 * ((angle - before) / 360.0).round();
                key(ms(p), "angle", round(before, 2))
            });
            (bones[*bone].name.clone(), keys.collect())
        });
        let mut fields = vec![("bones", angles.collect())];
        fields.extend(self.around(&times));
        let head = format!(
            "\"ms\":{},\"loop\":true,\"travel\":[{},0]",
            n.ms,
            round(travel, 5)
        );
        if !n.hem.is_empty() {
            // The hem is where the waist was, which only the whole motion tells.
            let motion = Motion::parse(&text::motion(&head, &root, &fields))?;
            let puppet = Puppet::new(self.character.clone(), motion)?;
            fields.push(("hems", self.hems(&puppet, &times)?));
        }
        fields.push(("blur", self.blur()?));
        Ok(text::motion(&head, &root, &fields))
    }

    /// What moves besides the bones.
    fn around(&self, times: &[f64]) -> [(&'static str, Vec<Track>); 2] {
        let n = self.numbers;
        let units = self.leg / self.character.unit();
        let keys = |name: &str, value: &dyn Fn(f64) -> String| -> Vec<String> {
            (times.iter())
                .map(|&p| key(round(p * n.ms, 3), name, value(p)))
                .collect()
        };
        let to = |value: &dyn Fn(f64) -> Pair| {
            let text = |p| format!("{:?}", value(p).map(|v| round(v * units, 5)));
            keys("to", &text)
        };
        let stretch = n.stretch.iter().map(|share| {
            let by = |p| round(1.0 + share * rise(n, p), 5).to_string();
            ("torso".into(), keys("by", &by))
        });
        let shoulder = n.shoulder.iter().map(|swing| {
            let keys = to(&|p| [-swing * arm_back(n, p), 0.0]);
            ("shoulder".into(), keys)
        });
        let loose = n.loose.iter().map(|loose| {
            let keys = to(&|p| {
                let rise = rise(n, p - loose.late / n.ms);
                [0, 1].map(|i| loose.at[i] - loose.swing[i] * rise)
            });
            (loose.name.clone(), keys)
        });
        [
            ("stretch", stretch.collect()),
            ("loose", shoulder.chain(loose).collect()),
        ]
    }

    fn hems(&self, puppet: &Puppet, times: &[f64]) -> Result<Vec<Track>, Failure> {
        let n = self.numbers;
        let track = |(name, late): &(String, f64)| {
            let part = numbers::skirt(self.character, &format!("hem.{name}"), name)?;
            let edges = |ms: f64| puppet.skirt_edges(part, ms).expect("it is a skirt");
            let keys = times.iter().map(|p| p * n.ms).map(|ms| {
                let [then, now] = [edges(ms - late), edges(ms)];
                let turn = [0, 1].map(|end| round(then[end] - now[end], 2));
                key(round(ms, 3), "turn", format_args!("{turn:?}"))
            });
            Ok((name.clone(), keys.collect()))
        };
        n.hem.iter().map(track).collect()
    }

    fn blur(&self) -> Result<Vec<Track>, Failure> {
        let n = self.numbers;
        let Some(blur) = &n.blur else {
            return Ok(Vec::new());
        };
        blur.tracks(self.character, &self.legs, |leg| {
            // Sharp on the ground. Once it has left, what is smeared is only the way
            // since then.
            let lands = [0.0, 0.5][leg] * n.ms;
            let air = (1.0 - n.ground) * n.ms;
            let long = blur.long.min(air - 1.0).max(0.0);
            let mut keys = [
                (0.0, 0.0, ""),
                (n.ground * n.ms, 0.0, ""),
                (n.ground * n.ms + long, long, r#","hold":true"#),
            ]
            .map(|(since, long, hold)| (round((lands + since) % n.ms, 3), long, hold));
            keys.sort_by(|a, b| a.0.total_cmp(&b.0));
            let keys = keys.map(|(ms, long, hold)| format!(r#"{{"ms":{ms},"long":{long}{hold}}}"#));
            keys.into()
        })
    }
}

/// Where an arm is between furthest in front, -1, and furthest back, 1, `p` rounds after
/// the foot on its side landed.
fn arm_back(n: &Numbers, p: f64) -> f64 {
    // Furthest back between the thigh at its highest and half a round after the foot
    // leaves, which is when the other leg is furthest back.
    let back = n.ground + (RAISED * (1.0 - n.ground) + 0.5) / 2.0;
    (TAU * (p - back)).cos()
}

/// Where the body is between its lowest and its highest, from -1 to 1.
fn rise(n: &Numbers, p: f64) -> f64 {
    let wave = (2.0 * TAU * (p - n.ground / 2.0)).cos();
    if n.ground < 0.5 { -wave } else { wave }
}

/// From `a` to `b` while `t` goes from 0 to 1, standing still at both ends.
fn ease(t: f64, a: f64, b: f64) -> f64 {
    a + (b - a) * t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
pub mod tests {
    use std::fmt::Write;

    use super::*;

    /// A shoe with its tip off the ground.
    pub const SHOE: [Pair; 3] = [[-10.0, 10.0], [14.0, 10.0], [23.0, 6.0]];

    /// Bones only: a leg of 100 px, and feet of any shape.
    pub fn character(sole: [Pair; 3]) -> Character {
        Character::parse(&text(sole)).unwrap()
    }

    pub fn text(sole: [Pair; 3]) -> String {
        let mut bones = String::from(
            r#"{"name":"pelvis","at":[0,-100]},{"name":"torso","parent":"pelvis","at":[0,0]}"#,
        );
        for side in SIDES {
            let [heel, ball, tip] = sole;
            for (name, parent, at) in [
                ("arm", "torso", [0.0, -50.0]),
                ("forearm", "arm", [0.0, 30.0]),
                ("thigh", "pelvis", [0.0, 0.0]),
                ("shin", "thigh", [4.0, 46.0]),
                ("foot", "shin", [-4.0, 44.0]),
                ("heel", "foot", heel),
                ("ball", "foot", ball),
                ("tip", "foot", tip),
            ] {
                let parent = match parent {
                    "torso" | "pelvis" => parent.into(),
                    _ => format!("{parent}_{side}"),
                };
                write!(
                    bones,
                    r#",{{"name":"{name}_{side}","parent":"{parent}","at":{at:?}}}"#
                )
                .unwrap();
            }
        }
        format!(
            r#"{{"skeleton":{{"unit":100,"bones":[{bones}]}},"pictures":{{"p":"p.png"}},"parts":[{{"name":"p","picture":"p","bones":["torso"],"joint":[0,0],"points":[0,0,9,0,0,9],"triangles":[0,1,2]}}]}}"#
        )
    }

    /// Those of the demo, without what needs more than bones.
    pub const RUN: &str = r#"{
    "ms": 640,
    "step": 1.1,
    "ground": 0.36,
    "ahead": -0.02,
    "height": 0.9,
    "bounce": 0.05,
    "lean": 12,
    "sway": 2,
    "foot": { "land": 8, "leave": 50 },
    "knee": { "lift": 50, "bend": 100 },
    "arm": { "swing": 42 },
    "elbow": { "bend": 85, "swing": 15 }
}"#;
    pub const WALK: &str = r#"{
    "ms": 1000,
    "step": 0.55,
    "ground": 0.62,
    "ahead": 0.03,
    "height": 0.967,
    "bounce": 0.044,
    "lean": 3,
    "sway": 1.2,
    "foot": { "land": 17, "leave": 46 },
    "knee": { "lift": 25, "bend": 62 },
    "arm": { "swing": 24 },
    "elbow": { "bend": 26, "swing": 14 }
}"#;

    #[test]
    fn the_torso_leans_as_the_numbers_say_and_the_head_stays_level() {
        // A torso that is drawn leaning, and a neck that swings below the head.
        let text = text([[-10.0, 10.0], [14.0, 10.0], [23.0, 10.0]]).replace(
            r#"{"name":"torso","parent":"pelvis","at":[0,0]}"#,
            r#"{"name":"torso","parent":"pelvis","at":[0,0],"angle":20},
               {"name":"neck","parent":"torso","at":[0,-50]},
               {"name":"head","parent":"neck","at":[0,-10],"angle":-20}"#,
        );
        let character = Character::parse(&text).unwrap();
        let follow = r#""follow": { "neck": { "late": 60, "swing": 8 } }, "ms""#;
        let numbers = Numbers::parse(&RUN.replacen(r#""ms""#, follow, 1)).unwrap();
        let gait = Gait::new(&character, &numbers).unwrap();
        for p in (0..50).map(|i| f64::from(i) / 50.0) {
            let angle = |name: &str| {
                let bone = character.bones().iter().position(|b| b.name == name);
                let bone = bone.unwrap();
                let (_, moved) = gait.others.iter().find(|(i, _)| *i == bone).unwrap();
                character.bones()[bone].angle + moved(p)
            };
            assert!((angle("torso") - numbers.lean).abs() <= numbers.sway + 1e-9);
            assert!((angle("torso") + angle("neck") + angle("head")).abs() < 1e-9);
        }
    }

    #[test]
    fn what_follows_swings_as_far_and_as_late_as_its_numbers_say() {
        let text = text(SHOE).replace(
            r#"{"name":"torso","parent":"pelvis","at":[0,0]}"#,
            r#"{"name":"torso","parent":"pelvis","at":[0,0]},
               {"name":"hair","parent":"torso","at":[0,-50]}"#,
        );
        let character = Character::parse(&text).unwrap();
        let bone = character.bones().iter().position(|b| b.name == "hair");
        let numbers = [0, 64].map(|late| {
            let follow = format!(r#""follow":{{"hair":{{"late":{late},"swing":8}}}},"ms""#);
            Numbers::parse(&RUN.replacen(r#""ms""#, &follow, 1)).unwrap()
        });
        let [at_once, later] = (numbers.each_ref()).map(|n| Gait::new(&character, n).unwrap());
        let hair = |gait: &Gait, p: f64| {
            let (_, moved) = gait.others.iter().find(|(i, _)| Some(*i) == bone).unwrap();
            moved(p)
        };
        let round = || (0..100).map(|i| f64::from(i) / 100.0);
        let most = round().map(|p| hair(&later, p)).fold(0.0, f64::max);
        let least = round().map(|p| hair(&later, p)).fold(0.0, f64::min);
        assert!(
            (most - 8.0).abs() < 0.1 && (least + 8.0).abs() < 0.1,
            "{least} to {most}"
        );
        // 64 of 640 ms.
        for p in round() {
            assert!((hair(&later, p + 0.1) - hair(&at_once, p)).abs() < 1e-9);
        }
    }

    #[test]
    fn soft_things_are_late_and_a_leg_is_sharp_on_the_ground() {
        let text = text(SHOE)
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
                {"name":"leg","picture":"p","bones":["shin_near"],"joint":[0,0],
                "loose":{"hair":[0,1,1]},"points":[0,0,9,0,0,40],"triangles":[0,1,2]},
                {"name":"skirt","picture":"p","bones":["torso"],"joint":[50,0],
                "skirt":{"legs":["thigh_near","thigh_far"],"waist":[[30,0],[70,0]],
                "hem":[[25,40],[75,40]],"along":30,"half":10,"most":70},
                "points":[30,0,70,0,25,40],"triangles":[0,1,2]},"#,
            );
        let character = Character::parse(&text).unwrap();
        let run = |late: [u32; 3]| {
            let [tail, hair, hem] = late;
            let more = format!(
                r#""soft":{{"tail":{{"hang":[3,5],"swing":[9,24],"late":[0,{tail}]}}}},
                "loose":{{"hair":{{"at":[0.01,0],"swing":[0,0.02],"late":{hair}}}}},
                "hem":{{"skirt":{{"late":{hem}}}}},
                "blur":{{"long":30,"parts":["tail","leg"]}},"ms""#
            );
            let numbers = Numbers::parse(&RUN.replacen(r#""ms""#, &more, 1)).unwrap();
            let motion = Motion::parse(&make(&character, &numbers).unwrap()).unwrap();
            Puppet::new(character.clone(), motion).unwrap()
        };
        let [at_once, later] = [[0, 0, 0], [144, 64, 32]].map(run);
        // The whole angle of the tip, which hangs on the two before it.
        let tip = |puppet: &Puppet, ms: f64| -> f64 {
            let bones = puppet.motion().values(ms).bones;
            let tail = bones.iter().filter(|(name, _)| name.starts_with("tail_"));
            tail.map(|(_, angle)| angle).sum()
        };
        let hair = |puppet: &Puppet, ms: f64| puppet.motion().values(ms).loose[0].1[1];
        let tips = || (0..640).map(|ms| tip(&later, f64::from(ms)));
        let (least, most) = (tips().fold(99.0, f64::min), tips().fold(-99.0, f64::max));
        assert!((least + 19.0).abs() < 0.2 && (most - 29.0).abs() < 0.2);
        let mut turned = 0.0_f64;
        for ms in (0..40).map(|i| f64::from(i) * 16.0) {
            assert!((tip(&later, ms + 144.0) - tip(&at_once, ms)).abs() < 0.2);
            assert!((hair(&later, ms + 64.0) - hair(&at_once, ms)).abs() < 1e-3);
            // The hem is where the waist was.
            let [then, now] = [ms - 32.0, ms].map(|ms| later.skirt_edges(2, ms).unwrap());
            let turn = later.motion().values(ms).hems[0].1;
            for end in [0, 1] {
                assert!((now[end] + turn[end] - then[end]).abs() < 0.5, "{ms} ms");
                turned = turned.max(turn[end].abs());
            }
        }
        assert!(turned > 3.0, "{turned}");

        // The near foot stands from 0 to 230 ms.
        let mut trail = piying::Trail::default();
        for ms in (0..40).map(|i| f64::from(i) * 16.0) {
            later.trail(ms, &mut trail);
            assert!(trail.parts.contains(&0), "the tail at {ms} ms");
            assert_eq!(trail.parts.contains(&1), ms > 230.0, "the leg at {ms} ms");
        }
    }

    #[test]
    fn the_feet_stand_and_leave_as_the_numbers_say() {
        // A shoe with its tip off the ground, and a bare foot that is flat.
        for tip in [6.0, 10.0] {
            let character = character([[-10.0, 10.0], [14.0, 10.0], [23.0, tip]]);
            for text in [RUN, WALK] {
                let numbers = Numbers::parse(text).unwrap();
                let motion = Motion::parse(&make(&character, &numbers).unwrap()).unwrap();
                let puppet = Puppet::new(character.clone(), motion).unwrap();
                let samples = check::samples(&puppet, &legs::find(&character).unwrap(), None);
                let share = |stand: &dyn Fn(bool, bool) -> bool| {
                    let those = samples
                        .iter()
                        .filter(|s| stand(s.feet[0].stands, s.feet[1].stands));
                    those.count() as f64 / samples.len() as f64
                };
                assert!((share(&|near, _| near) - numbers.ground).abs() < 0.06);
                let run = numbers.ground < 0.5;
                assert_eq!(share(&|near, far| !near && !far) > 0.0, run);
                assert_eq!(share(&|near, far| near && far) > 0.0, !run);
            }
        }
    }

    #[test]
    fn other_numbers_do_not_make_a_foot_slide() {
        let character = character(SHOE);
        for (text, changes) in [
            (
                WALK,
                &[
                    ("height", "0.967", "0.96"),
                    ("height", "0.967", "0.92"),
                    ("height", "0.967", "0.85"),
                    ("step", "0.55", "0.4"),
                    ("ground", "0.62", "0.52"),
                    ("lift", "25", "5"),
                    ("bend", "62", "100"),
                    ("land", "17", "25"),
                ][..],
            ),
            (
                RUN,
                &[
                    ("land", "8", "0"),
                    ("land", "8", "1"),
                    ("land", "8", "25"),
                    ("leave", "50", "70"),
                    ("height", "0.9", "0.8"),
                    ("ground", "0.36", "0.25"),
                    ("lift", "50", "15"),
                ],
            ),
        ] {
            for (name, from, to) in changes {
                let [from, to] = [from, to].map(|n| format!("\"{name}\": {n}"));
                assert!(text.contains(&from), "{from}");
                let numbers = Numbers::parse(&text.replace(&from, &to)).unwrap();
                if let Err(Failure(message)) = make(&character, &numbers) {
                    panic!("{to}: {message}");
                }
            }
        }
    }

    #[test]
    fn a_leg_too_short_is_an_error() {
        let character = character(SHOE);
        let numbers = Numbers::parse(&RUN.replace("1.1", "2")).unwrap();
        let Failure(message) = make(&character, &numbers).unwrap_err();
        assert!(
            message.starts_with("near foot at 0 ms: the leg is "),
            "{message}"
        );
        assert!(
            message.contains("\nfar foot at 320 ms: the leg is "),
            "{message}"
        );
    }
}
