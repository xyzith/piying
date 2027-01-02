use std::f64::consts::TAU;

use crate::read::Field;
use crate::soft::way;
use crate::{Bone, Error};

/// Cloth around two legs: its waist goes with a bone, from there it hangs down, and
/// the legs push its edges outwards.
#[derive(Clone, Debug)]
pub struct Skirt {
    /// The numbers of the thighs.
    pub legs: [usize; 2],
    /// How far down the thigh the cloth lies on it.
    along: f64,
    /// How far the thigh's surface is from its middle there.
    half: f64,
    /// How far the legs can push an edge, in radians.
    most: f64,
    /// The ends of the waist line, in the space of the part's bone: the back, the front.
    waist: [[f64; 2]; 2],
    /// From the waist to the hem, as drawn, at each end.
    down: [[f64; 2]; 2],
    /// 1 when the front is to the right, otherwise -1.
    forward: f64,
    /// Each point's share of the way from the back to the front, and from the waist to
    /// the hem.
    places: Vec<[f64; 2]>,
}

/// Over so many radians a change from one leg to the other, or to the cloth as it is
/// drawn, is smooth; and so one to the limit.
const SMOOTH: f64 = 0.15;
const SMOOTH_LIMIT: f64 = 0.2;
/// Further behind, in radians from straight down, a leg got there forwards, over the top.
const FURTHEST_BACK: f64 = TAU / 3.0;

impl Skirt {
    /// `points` are in the space of the part's bone.
    pub(crate) fn new(
        field: &Field,
        bones: &[Bone],
        joint: [f64; 2],
        points: impl Iterator<Item = [f64; 2]>,
    ) -> Result<Self, Error> {
        let skirt = field.object(&["legs", "waist", "hem", "along", "half", "most"])?;
        let pair = |name: &str| {
            let field = skirt.need(name)?;
            match <[Field; 2]>::try_from(field.list()?) {
                Ok(pair) => Ok((field, pair)),
                Err(_) => Err(field.error("expected two: the back, the front")),
            }
        };
        let (on, [back, front]) = pair("legs")?;
        let leg = |leg: &Field| leg.one_of("bone", bones.iter().map(|b| b.name.as_str()));
        let legs = [leg(&back)?, leg(&front)?];
        if legs[0] == legs[1] {
            return Err(on.error("expected two different bones"));
        }
        let ends = |name: &str| {
            let (field, [back, front]) = pair(name)?;
            let place = |p: &Field| p.pair().map(|[x, y]| [x - joint[0], y - joint[1]]);
            Ok((field, [place(&back)?, place(&front)?]))
        };
        let (on, waist) = ends("waist")?;
        let across = minus(waist[1], waist[0]);
        if across[0] == 0.0 {
            return Err(on.error("the back and the front are at the same x"));
        }
        let (on, hem) = ends("hem")?;
        let down = [minus(hem[0], waist[0]), minus(hem[1], waist[1])];
        // Also seen along the waist line, which may slope.
        let below = |d: &[f64; 2]| d[1] > 0.0 && cross(across, *d) * across[0] > 0.0;
        if !down.iter().all(below) {
            return Err(on.error("expected both ends further down than those of the waist"));
        }
        if (hem[1][0] - hem[0][0]) * across[0] <= 0.0 {
            return Err(on.error("the back and the front are the other way round at the waist"));
        }
        let most = skirt.need("most")?;
        let degrees = most.positive()?;
        if degrees > 90.0 {
            return Err(most.error("expected at most 90"));
        }
        Ok(Self {
            legs,
            along: skirt.need("along")?.positive()?,
            half: skirt.need("half")?.positive()?,
            most: degrees.to_radians(),
            waist,
            down,
            forward: across[0].signum(),
            places: points.map(|p| place(p, waist, down)).collect(),
        })
    }

    /// The angles of the back and the front edge at the waist, in radians from hanging
    /// straight down. `waist` is where the ends of the waist line are. `thigh` says
    /// where a place in the space of a thigh is.
    pub(crate) fn edges(
        &self,
        waist: [[f64; 2]; 2],
        thigh: impl Fn(usize, [f64; 2]) -> [f64; 2],
    ) -> [f64; 2] {
        [0, 1].map(|end| {
            // Towards the outside: a positive angle is to the left.
            let out = if end == 0 {
                self.forward
            } else {
                -self.forward
            };
            let pushed = self.legs.map(|leg| {
                let surface = thigh(leg, [-out * self.half, self.along]);
                // Forwards it counts on past straight up, or the edge of a leg kicked that
                // high would leap back; backwards no leg gets there.
                let ahead = -self.forward * angle(minus(surface, waist[end]));
                let ahead = if ahead < -FURTHEST_BACK {
                    ahead + TAU
                } else {
                    ahead
                };
                if end == 0 { -ahead } else { ahead }
            });
            let pushed = larger(pushed[0], pushed[1], SMOOTH);
            let pushed = -larger(-pushed, -self.most, SMOOTH_LIMIT);
            out * larger(pushed, out * angle(self.down[end]), SMOOTH)
        })
    }

    /// The ends of the waist line in the space of the part's bone.
    pub(crate) fn waist(&self) -> [[f64; 2]; 2] {
        self.waist
    }

    /// Where the points are. `of` places what lies in the space of the part's bone,
    /// `edges` and `hem` are the angles of the back and the front edge at the waist and
    /// at the hem.
    pub(crate) fn points(
        &self,
        of: impl Fn([f64; 2]) -> [f64; 2],
        edges: [f64; 2],
        hem: [f64; 2],
    ) -> impl Iterator<Item = [f64; 2]> {
        let drawn = self.down.map(angle);
        let turned = |angles: [f64; 2]| [angles[0] - drawn[0], angles[1] - drawn[1]];
        let (edges, hem) = (turned(edges), turned(hem));
        self.places.iter().map(move |&[across, down]| {
            let start = between(self.waist, across);
            let line = between(self.down, across);
            if down <= 0.0 {
                // The band above the waist line goes with the bone.
                return of([start[0] + line[0] * down, start[1] + line[1] * down]);
            }
            let share = |[a, b]: [f64; 2]| a + (b - a) * across;
            let (from, to) = (share(edges), share(hem));
            let on = down.min(1.0);
            let bent = way(line, from, (to - from) * on);
            let rest = way(line, to, 0.0);
            let [x, y] = of(start);
            let further = down - on;
            [
                x + bent[0] * on + rest[0] * further,
                y + bent[1] * on + rest[1] * further,
            ]
        })
    }
}

fn minus(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn between([a, b]: [[f64; 2]; 2], share: f64) -> [f64; 2] {
    [0, 1].map(|n| a[n] + (b[n] - a[n]) * share)
}

/// How far a direction is turned clockwise from straight down.
fn angle([x, y]: [f64; 2]) -> f64 {
    (-x).atan2(y)
}

/// The larger one of two numbers, but without a corner where they are less than
/// `smooth` apart.
fn larger(a: f64, b: f64, smooth: f64) -> f64 {
    let near = (smooth - (a - b).abs()).max(0.0);
    a.max(b) + near * near / (4.0 * smooth)
}

/// The shares of the way across and down whose place on the drawn cloth is `p`: on the
/// line between the two edges, both followed by the same share down.
fn place(p: [f64; 2], waist: [[f64; 2]; 2], down: [[f64; 2]; 2]) -> [f64; 2] {
    // (p - back(v)) × (front(v) - back(v)) = 0, a quadratic equation for v.
    let from = minus(p, waist[0]);
    let across = minus(waist[1], waist[0]);
    let wider = minus(down[1], down[0]);
    let a = -cross(down[0], wider);
    let b = cross(from, wider) - cross(down[0], across);
    let c = cross(from, across);
    let outside = |v: f64| (v - v.clamp(0.0, 1.0)).abs();
    let v = if a.abs() < 1e-9 * b.abs() {
        -c / b
    } else {
        let root = (b * b - 4.0 * a * c).max(0.0).sqrt();
        // Without losing digits where both are nearly the same.
        let q = -(b + root.copysign(b)) / 2.0;
        let (v, w) = (q / a, c / q);
        if outside(w) <= outside(v) { w } else { v }
    };
    let back = [0, 1].map(|n| waist[0][n] + down[0][n] * v);
    let line = [0, 1].map(|n| across[n] + wider[n] * v);
    let on = minus(p, back);
    // Above the waist the edges may meet, and the line between them has no length.
    let length = (line[0] * line[0] + line[1] * line[1]).max(1e-12);
    [(on[0] * line[0] + on[1] * line[1]) / length, v]
}
