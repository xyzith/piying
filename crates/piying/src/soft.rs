use crate::read::{Field, Object};
use crate::{Bone, Error};

/// How a part on a chain of bones bends as a whole: its middle line has each
/// bone's angle in the middle of that bone's stretch, and goes evenly from one
/// to the next between. So it has no corner, and every point keeps its distance
/// from the line.
#[derive(Clone, Debug)]
pub struct Soft {
    /// The numbers of the bones, from the root on.
    pub bones: Vec<usize>,
    /// The middle line from the root to the tip, as drawn.
    line: Vec<Stretch>,
    /// Where each point of the mesh is along the line.
    places: Vec<Beside>,
}

/// A straight piece of the middle line, half of what one bone has of it.
#[derive(Clone, Debug)]
struct Stretch {
    length: f64,
    /// Where it points to, length 1.
    along: [f64; 2],
}

/// Where a point is: this far along this stretch, and from there so far away.
#[derive(Clone, Debug)]
struct Beside {
    stretch: usize,
    on: f64,
    away: [f64; 2],
}

impl Soft {
    /// `points` are in the space of the first bone.
    pub(crate) fn new(
        part: &Object,
        bones: &[Bone],
        chain: Vec<usize>,
        joint: [f64; 2],
        points: impl Iterator<Item = [f64; 2]>,
    ) -> Result<Self, Error> {
        let field = part.need("tip")?;
        let tip = field.pair()?;
        let mut line = Vec::new();
        let mut end = [0.0; 2];
        let mut add = |[x, y]: [f64; 2], on: &Field| {
            let length = x.hypot(y);
            if length == 0.0 {
                return Err(on.error("it is at the joint before, so the part has no direction"));
            }
            let half = Stretch {
                length: length / 2.0,
                along: [x / length, y / length],
            };
            line.extend([half.clone(), half]);
            Ok(())
        };
        for (&bone, name) in chain.iter().zip(part.need("bones")?.list()?).skip(1) {
            let at = bones[bone].at;
            add(at, &name)?;
            end = [end[0] + at[0], end[1] + at[1]];
        }
        let last = [tip[0] - joint[0] - end[0], tip[1] - joint[1] - end[1]];
        add(last, &field)?;
        let places = points.map(|p| Beside::new(&line, p)).collect();
        Ok(Self {
            bones: chain,
            line,
            places,
        })
    }

    /// Where the points are in the space of the first bone. `angles` is how far each
    /// bone is turned against the first, in radians.
    pub(crate) fn points(&self, angles: &[f64]) -> impl Iterator<Item = [f64; 2]> {
        // The angle at the start and at the end of each stretch, and where it starts.
        let last = angles.len() - 1;
        let mut starts = Vec::with_capacity(self.line.len());
        let (mut at, mut from) = ([0.0; 2], angles[0]);
        for (i, stretch) in self.line.iter().enumerate() {
            let bone = i / 2;
            // The joints need not be halfway between two middles.
            let to = match i % 2 {
                0 => angles[bone],
                _ if bone == last => angles[last],
                _ => {
                    let (here, next) = (stretch.length, self.line[i + 1].length);
                    angles[bone] + (angles[bone + 1] - angles[bone]) * here / (here + next)
                }
            };
            starts.push((at, from, to));
            at = arc(at, stretch, from, to, stretch.length);
            from = to;
        }
        self.places.iter().map(move |place| {
            let stretch = &self.line[place.stretch];
            let (at, from, to) = starts[place.stretch];
            let [x, y] = arc(at, stretch, from, to, place.on);
            let angle = from + (to - from) * place.on / stretch.length;
            let [dx, dy] = turned(place.away, angle);
            [x + dx, y + dy]
        })
    }
}

impl Beside {
    /// The nearest place on the line.
    fn new(line: &[Stretch], p: [f64; 2]) -> Self {
        let mut start = [0.0; 2];
        let mut best = (f64::INFINITY, None);
        for (i, Stretch { length, along }) in line.iter().enumerate() {
            let from = [p[0] - start[0], p[1] - start[1]];
            let on = (from[0] * along[0] + from[1] * along[1]).clamp(0.0, *length);
            let away = [from[0] - along[0] * on, from[1] - along[1] * on];
            let distance = away[0].hypot(away[1]);
            if distance < best.0 {
                let place = Self {
                    stretch: i,
                    on,
                    away,
                };
                best = (distance, Some(place));
            }
            start = [start[0] + along[0] * length, start[1] + along[1] * length];
        }
        best.1.expect("the line has at least one stretch")
    }
}

fn turned([x, y]: [f64; 2], angle: f64) -> [f64; 2] {
    let (sin, cos) = angle.sin_cos();
    [cos * x - sin * y, sin * x + cos * y]
}

/// Where a stretch has come to after `on` px, while its angle goes evenly `from` the
/// one `to` the other.
fn arc(at: [f64; 2], stretch: &Stretch, from: f64, to: f64, on: f64) -> [f64; 2] {
    let by = (to - from) * on / stretch.length;
    let [dx, dy] = way(stretch.along, from, by);
    [at[0] + dx * on, at[1] + dy * on]
}

/// The average direction while `along` turns evenly from `angle` on, `by` in all.
pub(crate) fn way(along: [f64; 2], angle: f64, by: f64) -> [f64; 2] {
    // The chord of an arc points to its middle, and is this much shorter.
    let half = by / 2.0;
    let share = if half.abs() < 1e-6 {
        1.0
    } else {
        half.sin() / half
    };
    turned(along, angle + half).map(|v| v * share)
}
