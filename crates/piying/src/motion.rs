use crate::read::{self, Field};
use crate::{Error, json};

/// How a character moves: keys for the angles of its bones and for its place.
#[derive(Clone, Debug)]
pub struct Motion {
    pub(crate) ms: f64,
    pub(crate) looped: bool,
    /// How far each round starts from the one before, in units.
    pub(crate) travel: [f64; 2],
    /// In units.
    pub(crate) root: Vec<Key<2>>,
    /// Name of the bone → its angle on top of the one at rest, in degrees.
    pub(crate) bones: Vec<Track<1>>,
    pub(crate) order: Vec<Order>,
    /// Name of the bone → how much longer and narrower the parts on it are.
    pub(crate) stretch: Vec<Track<1>>,
    /// Name → how far what goes along with it in the character moves, in units.
    pub(crate) loose: Vec<Track<2>>,
    /// Name of the part → how much further the edges of its hem are turned than those
    /// of its waist, in degrees: the back, the front.
    pub(crate) hems: Vec<Track<2>>,
    /// Name of the part → what is drawn in its place.
    pub(crate) shown: Vec<(String, Vec<Shown>)>,
    /// Name of the part → for how many ms it is smeared.
    pub(crate) blur: Vec<Track<1>>,
}

/// What a motion says at one time, for a program that makes others from it. Each is
/// under its name, in the units of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Values<'a> {
    /// On top of the angle at rest, in degrees.
    pub bones: Vec<(&'a str, f64)>,
    pub stretch: Vec<(&'a str, f64)>,
    pub loose: Vec<(&'a str, [f64; 2])>,
    pub hems: Vec<(&'a str, [f64; 2])>,
    pub shown: Vec<(&'a str, Option<&'a str>)>,
    /// The moves that make the order of the parts.
    pub order: &'a [Move],
}

/// A name of the character's and the keys for it.
pub(crate) type Track<const N: usize> = (String, Vec<Key<N>>);

#[derive(Clone, Debug)]
pub(crate) struct Key<const N: usize> {
    pub ms: f64,
    pub value: [f64; N],
    /// Keeps the value until the next key.
    pub hold: bool,
}

/// From `ms` on, this part is drawn in the place, or none.
#[derive(Clone, Debug)]
pub(crate) struct Shown {
    pub ms: f64,
    pub part: Option<String>,
}

/// From `ms` on, the parts stand as in the character, with these moves made.
#[derive(Clone, Debug)]
pub(crate) struct Order {
    pub ms: f64,
    pub moves: Vec<Move>,
}

/// Puts a part directly in front of another one, or behind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub part: String,
    pub beside: String,
    /// In front of the part beside, otherwise behind it.
    pub over: bool,
}

impl Motion {
    /// Reads a motion (docs/format.md); skips a character in the same file.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let json = json::parse(text)?;
        let file = read::file(&json)?;
        let motion = file.need("motion")?.object(&[
            "ms", "loop", "travel", "root", "bones", "order", "stretch", "loose", "hems", "shown",
            "blur",
        ])?;
        let ms = motion.need("ms")?.positive()?;
        let looped = motion.get("loop").map_or(Ok(false), |l| l.bool())?;
        let travel = match motion.get("travel") {
            Some(travel) if !looped => {
                return Err(travel.error("only a motion with \"loop\": true travels"));
            }
            Some(travel) => travel.pair()?,
            None => [0.0; 2],
        };
        let times = Times { ms, looped };
        let root = match motion.get("root") {
            Some(root) => times.keys(&root, "to", |to| to.pair())?,
            None => vec![Key {
                ms: 0.0,
                value: [0.0; 2],
                hold: false,
            }],
        };
        let bones = named(&motion, "bones", |keys| {
            times.keys(keys, "angle", |angle| Ok([angle.number()?]))
        })?;
        let order = match motion.get("order") {
            Some(order) => times.list(&order, &["ms", "moves"], |ms, entry| {
                let moves = entry.need("moves")?.list()?;
                let moves = moves.iter().map(read_move).collect::<Result<_, _>>()?;
                Ok(Order { ms, moves })
            })?,
            None => Vec::new(),
        };
        let stretch = named(&motion, "stretch", |keys| {
            times.keys(keys, "by", |by| Ok([by.positive()?]))
        })?;
        let loose = named(&motion, "loose", |keys| {
            times.keys(keys, "to", |to| to.pair())
        })?;
        let hems = named(&motion, "hems", |keys| {
            times.keys(keys, "turn", |turn| turn.pair())
        })?;
        let shown = named(&motion, "shown", |list| {
            times.list(list, &["ms", "part"], |ms, entry| {
                let part = entry.need("part")?;
                let part = match part.is_null() {
                    true => None,
                    false => Some(part.string()?.into()),
                };
                Ok(Shown { ms, part })
            })
        })?;
        let blur = named(&motion, "blur", |keys| {
            times.keys(keys, "long", |long| match long.number()? {
                n if n >= 0.0 => Ok([n]),
                _ => Err(long.error("expected 0 or more")),
            })
        })?;
        Ok(Self {
            ms,
            looped,
            travel,
            root,
            bones,
            order,
            stretch,
            loose,
            hems,
            shown,
            blur,
        })
    }

    /// How long it takes; one round of it, if it loops.
    pub fn ms(&self) -> f64 {
        self.ms
    }

    pub fn loops(&self) -> bool {
        self.looped
    }

    /// How much further each round of a loop is, in the character's `unit`.
    pub fn travel(&self) -> [f64; 2] {
        self.travel
    }

    /// When in a round the order of the parts or what is drawn may change; also its
    /// start, where the character's own order is back.
    pub fn order_changes(&self) -> impl Iterator<Item = f64> {
        let order = self.order.iter().map(|entry| entry.ms);
        let shown = self.shown.iter().flat_map(|(_, list)| list);
        let changes = order.chain(shown.map(|entry| entry.ms));
        let start = (!self.order.is_empty() || !self.shown.is_empty()).then_some(0.0);
        start.into_iter().chain(changes)
    }

    /// What it says `ms` after its start.
    pub fn values(&self, ms: f64) -> Values<'_> {
        let (_, t) = self.time(if ms.is_finite() { ms } else { 0.0 });
        let order = self.order.partition_point(|entry| entry.ms <= t);
        let shown = self.shown.iter().filter_map(|(name, list)| {
            let entry = list.partition_point(|entry| entry.ms <= t).checked_sub(1)?;
            Some((name.as_str(), list[entry].part.as_deref()))
        });
        Values {
            bones: self.all_at(&self.bones, t, |[v]| v),
            stretch: self.all_at(&self.stretch, t, |[v]| v),
            loose: self.all_at(&self.loose, t, |v| v),
            hems: self.all_at(&self.hems, t, |v| v),
            shown: shown.collect(),
            order: (order.checked_sub(1)).map_or(&[], |i| &self.order[i].moves),
        }
    }

    fn all_at<'a, const N: usize, T>(
        &self,
        tracks: &'a [Track<N>],
        t: f64,
        value: impl Fn([f64; N]) -> T,
    ) -> Vec<(&'a str, T)> {
        let at = |track: &'a Track<N>| (track.0.as_str(), value(self.at(track, t)));
        tracks.iter().map(at).collect()
    }

    /// The round `ms` is in, and the time in that round.
    pub(crate) fn time(&self, ms: f64) -> (f64, f64) {
        if !self.looped {
            return (0.0, ms.clamp(0.0, self.ms));
        }
        let round = (ms / self.ms).floor();
        (round, (ms - round * self.ms).clamp(0.0, self.ms))
    }

    pub(crate) fn root_at(&self, t: f64) -> [f64; 2] {
        value_at(&self.root, t, self.looped.then_some((self.ms, self.travel)))
    }

    /// The value of one of its tracks at the time `t` of a round.
    pub(crate) fn at<const N: usize>(&self, (_, keys): &Track<N>, t: f64) -> [f64; N] {
        value_at(keys, t, self.looped.then_some((self.ms, [0.0; N])))
    }
}

/// The value at the time `t`. `round`: how long a round of a loop is, and how
/// much further the values of the next one are.
fn value_at<const N: usize>(keys: &[Key<N>], t: f64, round: Option<(f64, [f64; N])>) -> [f64; N] {
    let next = keys.partition_point(|key| key.ms <= t);
    let last = keys.len() - 1;
    // The key before and the one after, each with the round it is in.
    let (before, after) = match (next, round) {
        (0, None) => return keys[0].value,
        (0, _) => ((last, -1.0), (0, 0.0)),
        (_, None) if next > last => return keys[last].value,
        (_, _) if next > last => ((last, 0.0), (0, 1.0)),
        _ => ((next - 1, 0.0), (next, 0.0)),
    };
    let (ms, further) = round.unwrap_or((0.0, [0.0; N]));
    let time = |(i, round): (usize, f64)| keys[i].ms + round * ms;
    let value = |(i, round): (usize, f64), n: usize| keys[i].value[n] + round * further[n];
    let share = if keys[before.0].hold {
        0.0
    } else {
        (t - time(before)) / (time(after) - time(before))
    };
    std::array::from_fn(|n| {
        let from = value(before, n);
        from + (value(after, n) - from) * share
    })
}

/// What is under the names in the field, if there is one.
fn named<T>(
    motion: &read::Object,
    field: &str,
    read: impl Fn(&Field) -> Result<T, Error>,
) -> Result<Vec<(String, T)>, Error> {
    let Some(field) = motion.get(field) else {
        return Ok(Vec::new());
    };
    (field.entries()?.named())
        .map(|(name, field)| Ok((name.into(), read(&field)?)))
        .collect()
}

/// What a time in the motion may be.
struct Times {
    ms: f64,
    looped: bool,
}

impl Times {
    /// At least one object with a `ms` each, every one later than the one before.
    fn list<T>(
        &self,
        field: &Field,
        known: &[&str],
        read: impl Fn(f64, &read::Object) -> Result<T, Error>,
    ) -> Result<Vec<T>, Error> {
        let mut before = None;
        let mut out = Vec::new();
        for item in field.some()? {
            let item = item.object(known)?;
            let at = item.need("ms")?;
            let ms = at.number()?;
            if ms < 0.0 {
                return Err(at.error("expected 0 or more"));
            }
            if ms > self.ms {
                return Err(at.error(format_args!("the motion ends at {}", self.ms)));
            }
            if self.looped && ms == self.ms {
                return Err(at.error("the end of a loop is the start of its next round"));
            }
            if before.is_some_and(|before| ms <= before) {
                return Err(at.error("expected a later time than the one before"));
            }
            before = Some(ms);
            out.push(read(ms, &item)?);
        }
        Ok(out)
    }

    fn keys<const N: usize>(
        &self,
        field: &Field,
        name: &str,
        read: impl Fn(&Field) -> Result<[f64; N], Error>,
    ) -> Result<Vec<Key<N>>, Error> {
        self.list(field, &["ms", name, "hold"], |ms, key| {
            Ok(Key {
                ms,
                value: read(&key.need(name)?)?,
                hold: key.get("hold").map_or(Ok(false), |h| h.bool())?,
            })
        })
    }
}

fn read_move(field: &Field) -> Result<Move, Error> {
    let entry = field.object(&["part", "over", "under"])?;
    let (beside, over) = match (entry.get("over"), entry.get("under")) {
        (Some(over), None) => (over, true),
        (None, Some(under)) => (under, false),
        _ => return Err(field.error("expected one of over and under")),
    };
    let part = entry.need("part")?.string()?;
    if beside.string()? == part {
        return Err(beside.error("expected another part"));
    }
    Ok(Move {
        part: part.into(),
        beside: beside.string()?.into(),
        over,
    })
}
