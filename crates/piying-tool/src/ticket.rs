//! A motion in the form that a Quick Brown Fox ticket plays: the places of all points
//! at every key. What its page takes is in that repo, in art/motion.md.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

use piying::{Character, Pose, Puppet};

use crate::legs::bounds;
use crate::{Failure, of_file, quoted, round, write};

/// About one key for each picture of a screen, in ms.
const EVERY: usize = 16;
pub const SIDE: f64 = 4096.0;
const FRAMES: usize = 500;
const LAYERS: usize = 64;
const POINTS: usize = 5000;
const TRIANGLES: usize = 10_000;
const PLACE: f64 = 10_000.0;
const BYTES: usize = 3 * 1024 * 1024;
/// Crossing the picture may take so long.
const LONGEST: usize = 10 * 60 * 1000;

/// Writes the files and gives what is to be printed.
pub fn make(
    puppet: &Puppet,
    folder: &Path,
    out: &Path,
    across: Option<f64>,
) -> Result<String, Failure> {
    let pictures = pictures(puppet, folder)?;
    let film = Film::new(puppet, across)?;
    let json = film.json(puppet, &pictures);
    let bytes = json.len() + pictures.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
    if bytes > BYTES {
        return Err(Failure(format!(
            "the JSON and the pictures have {:.1} MB, a ticket takes 3 MB",
            bytes as f64 / 1024.0 / 1024.0
        )));
    }
    let into = out.parent().unwrap_or(Path::new(""));
    std::fs::create_dir_all(into).map_err(of_file(&into.to_string_lossy()))?;
    let own = puppet.character().pictures().iter();
    let own: Vec<_> = own.map(|p| folder.join(&p.file).canonicalize()).collect();
    let copies: Vec<_> = pictures.iter().map(|(name, _)| into.join(name)).collect();
    if copies.iter().any(|to| to == out) {
        return Err(Failure(format!(
            "-o: {} is the name of a picture written next to it; use another name",
            out.display()
        )));
    }
    for to in copies.iter().map(|to| to.as_path()).chain([out]) {
        if to
            .canonicalize()
            .is_ok_and(|to| own.iter().flatten().any(|from| *from == to))
        {
            let to = to.to_string_lossy();
            return Err(Failure(format!(
                "-o: {to} is a picture of the character; write somewhere else"
            )));
        }
    }
    for (name, bytes) in &pictures {
        write(into.join(name), bytes)?;
    }
    write(out, json.as_bytes())?;
    let [x, y] = film.origin;
    let (width, height, frames) = (film.width, film.height, film.frames.len());
    Ok(format!(
        "{{\"width\":{width},\"height\":{height},\"origin\":[{x},{y}],\"frames\":{frames}}}\n"
    ))
}

/// For each part its picture, under the part's name: two parts may share one file,
/// but in a ticket every mesh has its own.
fn pictures(puppet: &Puppet, folder: &Path) -> Result<Vec<(String, Vec<u8>)>, Failure> {
    let character = puppet.character();
    let parts = character.parts();
    if parts.len() > LAYERS {
        let n = parts.len();
        return Err(Failure(format!(
            "parts: {n} parts, a ticket takes at most {LAYERS}"
        )));
    }
    let picture = |(i, part): (usize, &piying::Part)| {
        let most = |what: &str, n: usize, most: usize| {
            if n > most {
                return Err(Failure(format!(
                    "parts[{i}].{what}: {n} {what}, a ticket takes at most {most}"
                )));
            }
            Ok(())
        };
        most("points", part.points.len(), POINTS)?;
        most("triangles", part.triangles.len(), TRIANGLES)?;
        let from = folder.join(&character.pictures()[part.picture].file);
        let kind = from.extension().unwrap_or_default().to_string_lossy();
        let name = format!("{}.{kind}", part.name);
        let plain = |c: char| c.is_ascii_alphanumeric() || "_.-".contains(c);
        if !name.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !name.chars().all(plain)
            || name.len() > 100
        {
            return Err(Failure(format!(
                "parts[{i}].name: a ticket takes only letters, digits, \".\", \"_\" and \"-\", \
                 a letter or digit first, and at most 100 with the file's ending, not {name:?}"
            )));
        }
        let bytes = std::fs::read(&from).map_err(of_file(&from.to_string_lossy()))?;
        Ok((name, bytes))
    };
    parts.iter().enumerate().map(picture).collect()
}

struct Film {
    width: f64,
    height: f64,
    /// Where the character's origin is in the first frame.
    origin: [f64; 2],
    frames: Vec<Frame>,
}

struct Frame {
    /// How long until the next one.
    ms: usize,
    /// Changes evenly into the next one; otherwise it stays until then.
    tween: bool,
    /// The parts' numbers from back to front.
    order: Vec<u32>,
    /// Of all parts, in the film's px.
    points: Vec<[f64; 2]>,
}

impl Film {
    fn new(puppet: &Puppet, across: Option<f64>) -> Result<Self, Failure> {
        let motion = puppet.motion();
        let places = places_of(puppet.character());
        // Those of parts that are not drawn are somewhere, and do not count.
        let drawn = |points: &[[f64; 2]], order: &[u32]| {
            let parts = order.iter().map(|&part| places[part as usize].clone());
            bounds(parts.flat_map(|part| points[part].iter().copied()))
        };
        let mut pose = Pose::default();
        let mut at = |ms: f64| {
            puppet.pose(ms, &mut pose);
            let points = pose.points.iter().map(|p| p.map(f64::from));
            let [x, y] = pose.root;
            let points: Vec<[f64; 2]> = points.map(|[u, v]| [u + x, v + y]).collect();
            (points, pose.order.clone())
        };
        let travel = motion.travel().map(|v| v * puppet.character().unit());
        let (points, order) = at(0.0);
        let [_, _, front, _] = drawn(&points, &order);
        let end = match across {
            None => (motion.ms().round() as usize).max(1),
            Some(_) if travel[0] <= 0.0 => {
                return Err(Failure(
                    "motion.travel: --across needs a motion that goes to the right".into(),
                ));
            }
            Some(width) => {
                let gone = |&ms: &usize| {
                    let (points, order) = at(ms as f64);
                    drawn(&points, &order)[0] >= front + width
                };
                let end = (0..=LONGEST).step_by(EVERY).find(gone);
                end.ok_or_else(|| {
                    Failure("--across: it takes longer than 10 minutes, too slow".into())
                })?
            }
        };
        // The last key of what does not go on is the end itself, and stays for one more.
        let ends = across.is_some() || !motion.loops();
        let times = times(motion, end, ends)?;
        let stop = if ends { end + EVERY } else { end };
        let mut frames = Vec::new();
        for (i, &ms) in times.iter().enumerate() {
            let (mut points, order) = at(ms as f64);
            if across.is_none() {
                let [x, y] = travel.map(|v| v * ms as f64 / motion.ms());
                points.iter_mut().for_each(|p| *p = [p[0] - x, p[1] - y]);
            }
            let next = times.get(i + 1);
            frames.push(Frame {
                ms: next.unwrap_or(&stop) - ms,
                // It does not run back through the picture.
                tween: next.is_some() || !ends,
                order,
                points,
            });
        }
        // The ground is in the picture too.
        let all = frames.iter().flat_map(|f| {
            let [left, top, right, bottom] = drawn(&f.points, &f.order);
            [[left, top], [right, bottom]]
        });
        let [left, top, right, bottom] = bounds(all.chain([[0.0, 0.0]]));
        let (left, width) = match across {
            Some(width) => (front, width),
            None => (left.floor(), right.ceil() - left.floor()),
        };
        // Outside by less than is rounded away.
        let origin = [-left, -top.floor()].map(|v| round(v, 2));
        let height = bottom.ceil() - top.floor();
        for (what, side) in [("wide", width), ("high", height)] {
            if side > SIDE {
                return Err(Failure(format!(
                    "the picture is {side} px {what}, a ticket takes at most {SIDE}"
                )));
            }
        }
        for frame in &mut frames {
            for [x, y] in &mut frame.points {
                [*x, *y] = [*x + origin[0], *y + origin[1]].map(|v| round(v, 2));
                if x.abs().max(y.abs()) > PLACE {
                    return Err(Failure(format!(
                        "a point is at {x}, {y}, a ticket takes at most {PLACE} either way"
                    )));
                }
            }
        }
        Ok(Self {
            width,
            height,
            origin,
            frames,
        })
    }

    fn json(&self, puppet: &Puppet, pictures: &[(String, Vec<u8>)]) -> String {
        let parts = puppet.character().parts();
        let list = |points: &[[f64; 2]]| {
            let numbers = points
                .as_flattened()
                .iter()
                .map(|v| round(*v, 3).to_string());
            numbers.collect::<Vec<_>>().join(",")
        };
        let meshes = parts.iter().zip(pictures).map(|(part, (name, _))| {
            let (name, points) = (quoted(name), list(&part.points));
            let corners = part.triangles.as_flattened();
            format!("{name}:{{\"points\":[{points}],\"triangles\":{corners:?}}}")
        });
        let places = places_of(puppet.character());
        let frames = self.frames.iter().enumerate().map(|(i, frame)| {
            let layers = frame.order.iter().map(|&part| {
                let part = part as usize;
                let name = quoted(&pictures[part].0);
                let to = list(&frame.points[places[part].clone()]);
                format!("{{\"picture\":{name},\"to\":[{to}]}}")
            });
            format!("\"f{i}\":[{}]", layers.collect::<Vec<_>>().join(","))
        });
        let keys = self.frames.iter().enumerate().map(|(i, frame)| {
            let ms = frame.ms;
            let tween = if frame.tween {
                format!(",\"tween\":{ms}")
            } else {
                String::new()
            };
            format!("{{\"frame\":\"f{i}\",\"ms\":{ms}{tween}}}")
        });
        let loops = match puppet.motion().loops() {
            true => format!(",\"loop\":[0,{}]", self.frames.len()),
            false => String::new(),
        };
        let lines = |all: Vec<String>| all.join(",\n");
        format!(
            "{{\"width\":{},\"height\":{}{loops},\n\"pictures\":{{\n{}\n}},\n\
             \"frames\":{{\n{}\n}},\n\"keys\":[{}]}}\n",
            self.width,
            self.height,
            lines(meshes.collect()),
            lines(frames.collect()),
            keys.collect::<Vec<_>>().join(",")
        )
    }
}

/// Where the points of each part are in the list of all.
fn places_of(character: &Character) -> Vec<Range<usize>> {
    let mut end = 0;
    let parts = character.parts().iter().map(|part| {
        let from = end;
        end += part.points.len();
        from..end
    });
    parts.collect()
}

/// When the keys are, in whole ms: evenly from the start to the end, and where the order
/// of the parts changes, for a ticket changes it only at a key.
fn times(motion: &piying::Motion, end: usize, last: bool) -> Result<Vec<usize>, Failure> {
    let rounds = (end as f64 / motion.ms()).ceil() as usize;
    let mut changes: BTreeSet<usize> = BTreeSet::new();
    for round in 0..rounds {
        let start = round as f64 * motion.ms();
        changes.extend(
            motion
                .order_changes()
                .map(|ms| (start + ms).ceil() as usize),
        );
    }
    changes.retain(|&ms| ms < end);
    if last {
        changes.insert(end);
    }
    if changes.len() <= FRAMES {
        // Closer together, the even ones alone would be too many.
        for every in EVERY.max(end.div_ceil(FRAMES))..=end.max(EVERY) {
            let mut times = changes.clone();
            times.extend((0..end).step_by(every));
            if times.len() <= FRAMES {
                return Ok(times.into_iter().collect());
            }
        }
    }
    Err(Failure(format!(
        "motion.order: with so many changes there are more than {FRAMES} frames"
    )))
}

#[cfg(test)]
mod tests {
    use piying::Motion;
    use piying::json::{self, Json};

    use super::*;
    use crate::gait::{
        self,
        tests::{RUN, SHOE, text},
    };
    use crate::numbers::Numbers;

    /// A run of so many ms with a part on the body and one on a shin, that change
    /// places for a while.
    fn runs(ms: u32) -> Puppet {
        let character = text(SHOE).replace(
            r#""parts":["#,
            r#""parts":[{"name":"q","picture":"p","bones":["shin_near"],
                "joint":[0,0],"points":[0,0,9,0,0,40],"triangles":[0,1,2]},"#,
        );
        let character = Character::parse(&character).unwrap();
        let numbers = RUN.replace(r#""ms": 640"#, &format!(r#""ms": {ms}"#));
        let motion = gait::make(&character, &Numbers::parse(&numbers).unwrap()).unwrap();
        let order = r#""order":[{"ms":163,"moves":[{"part":"q","over":"p"}]},
            {"ms":451,"moves":[]}],"root""#;
        let motion = Motion::parse(&motion.replace(r#""root""#, order)).unwrap();
        Puppet::new(character, motion).unwrap()
    }

    fn get<'a>(json: &'a Json, name: &str) -> &'a Json {
        let Json::Object(fields) = json else {
            panic!("no object with {name}");
        };
        &fields.iter().find(|(key, _)| key == name).unwrap().1
    }

    fn list(json: &Json) -> &[Json] {
        let Json::Array(items) = json else {
            panic!("no list");
        };
        items
    }

    fn number(json: &Json) -> f64 {
        let Json::Number(number) = json else {
            panic!("no number");
        };
        *number
    }

    #[test]
    fn places_and_order_are_those_of_the_skeleton() {
        // The last one takes longer than 500 frames of 16 ms.
        for (ms, across) in [(640, None), (640, Some(1200.0)), (2000, Some(1000.0))] {
            let puppet = runs(ms);
            let film = Film::new(&puppet, across).unwrap();
            let pictures = ["q.png", "p.png"].map(|name| (name.into(), Vec::new()));
            let json = json::parse(&film.json(&puppet, &pictures)).unwrap();
            let keys = list(get(&json, "keys"));
            assert!(keys.len() <= FRAMES);
            let loops: Vec<f64> = list(get(&json, "loop")).iter().map(number).collect();
            assert_eq!(loops, [0.0, keys.len() as f64]);
            let layers = |key: &Json| {
                let Json::String(frame) = get(key, "frame") else {
                    panic!("no name");
                };
                list(get(get(&json, "frames"), frame))
            };
            // The points of both parts, in the order of the character.
            let places = |key: &Json| {
                let of = |name: &str| {
                    let name = Json::String(name.into());
                    let layer = layers(key).iter().find(|l| *get(l, "picture") == name);
                    list(get(layer.unwrap(), "to")).iter().map(number)
                };
                of("q.png").chain(of("p.png")).collect::<Vec<f64>>()
            };
            let travel = puppet.motion().travel()[0] * puppet.character().unit();
            let mut pose = Pose::default();
            let mut start = 0.0;
            let mut orders = BTreeSet::new();
            for (i, key) in keys.iter().enumerate() {
                let long = number(get(key, "ms"));
                let last = i + 1 == keys.len();
                let (from, to) = (places(key), places(&keys[(i + 1) % keys.len()]));
                for part in [0.0, 0.5, 0.95] {
                    // A crossing stays in its last frame.
                    if last && across.is_some() && part > 0.0 {
                        continue;
                    }
                    let ms = start + part * long;
                    puppet.pose(ms, &mut pose);
                    let gone = if across.is_none() {
                        travel * ms / puppet.motion().ms()
                    } else {
                        0.0
                    };
                    let [x, y] = [
                        pose.root[0] - gone + film.origin[0],
                        pose.root[1] + film.origin[1],
                    ];
                    for (k, point) in pose.points.as_flattened().iter().enumerate() {
                        let true_place = f64::from(*point) + if k % 2 == 0 { x } else { y };
                        let shown = from[k] + part * (to[k] - from[k]);
                        assert!((shown - true_place).abs() < 0.5, "{k} at {ms} ms");
                    }
                    let shown: Vec<&Json> = layers(key).iter().map(|l| get(l, "picture")).collect();
                    let names = pose
                        .order
                        .iter()
                        .map(|&part| ["q.png", "p.png"][part as usize]);
                    let names: Vec<Json> = names.map(|name| Json::String(name.into())).collect();
                    assert!(shown.into_iter().eq(&names), "order at {ms} ms");
                    orders.insert(pose.order.clone());
                }
                start += long;
            }
            assert_eq!(orders.len(), 2);
            let xs = |key: &Json| places(key).into_iter().step_by(2).collect::<Vec<f64>>();
            if let Some(width) = across {
                assert_eq!(film.width, width);
                assert!(xs(&keys[0]).iter().all(|x| *x <= 0.5));
                assert!(xs(&keys[keys.len() - 1]).iter().all(|x| *x >= width - 0.5));
            } else {
                assert_eq!(start, 640.0);
                assert!(
                    keys.iter()
                        .flat_map(xs)
                        .all(|x| (0.0..=film.width).contains(&x))
                );
            }
        }
    }

    #[test]
    fn what_a_ticket_cannot_play_is_an_error() {
        let folder = std::env::temp_dir().join(format!("piying-limits-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let out = folder.join("new/run.json");
        let refused = |character: &str| {
            let character = Character::parse(character).unwrap();
            let motion = Motion::parse(r#"{"motion":{"ms":320,"loop":true}}"#).unwrap();
            let puppet = Puppet::new(character, motion).unwrap();
            let Failure(why) = make(&puppet, &folder, &out, None).unwrap_err();
            why
        };
        let few = text(SHOE);
        std::fs::write(folder.join("p.png"), vec![0; 4 << 20]).unwrap();
        let bytes = refused(&few);
        std::fs::write(folder.join("p.png"), "small").unwrap();
        let points = format!("[{}0,0,9,0,0,9]", "0,0,".repeat(POINTS));
        let many = refused(&few.replace("[0,0,9,0,0,9]", &points));
        let written = out.exists();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(bytes.ends_with("a ticket takes 3 MB"), "{bytes}");
        assert!(many.starts_with("parts[0].points: 5003 points"), "{many}");
        assert!(!written);
    }

    #[test]
    fn writes_over_no_picture() {
        let character = r#"{"skeleton":{"unit":100,"bones":[{"name":"body","at":[0,-50]}]},
            "pictures":{"p":"drawn.png"},"parts":[{"name":"p","picture":"p","bones":["body"],
            "joint":[0,0],"points":[0,0,9,0,0,9],"triangles":[0,1,2]}]}"#;
        let motion = r#"{"motion":{"ms":320,"loop":true,"root":[{"ms":0,"to":[0,0]}]}}"#;
        let (character, motion) = (Character::parse(character), Motion::parse(motion));
        let puppet = Puppet::new(character.unwrap(), motion.unwrap()).unwrap();
        let folder = std::env::temp_dir().join(format!("piying-ticket-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("drawn.png"), "drawn").unwrap();
        let made = |out: &str| make(&puppet, &folder, &folder.join(out), None);
        let refused = [made("drawn.png"), made("p.png"), made("new/p.png")].map(|r| r.is_err());
        let drawn = std::fs::read(folder.join("drawn.png")).unwrap();
        let good = made("new/run.json").is_ok();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            (refused, drawn.as_slice(), good),
            ([true; 3], &b"drawn"[..], true)
        );
    }

    #[test]
    fn a_motion_that_plays_once_stays_at_its_end_and_hidden_parts_take_no_room() {
        let character = r#"{"skeleton":{"unit":100,"bones":[{"name":"body","at":[0,-50]}]},
            "pictures":{"p":"p.png"},"parts":[
            {"name":"p","picture":"p","bones":["body"],"joint":[0,0],
            "points":[0,0,9,0,0,9],"triangles":[0,1,2]},
            {"name":"q","instead_of":"p","picture":"p","bones":["body"],"joint":[0,0],
            "points":[0,0,900,0,0,9],"triangles":[0,1,2]}]}"#;
        let motion = r#"{"motion":{"ms":100,"root":[{"ms":0,"to":[0,0]},{"ms":100,"to":[1,0]}]}}"#;
        let (character, motion) = (Character::parse(character), Motion::parse(motion));
        let puppet = Puppet::new(character.unwrap(), motion.unwrap()).unwrap();
        let film = Film::new(&puppet, None).unwrap();
        assert_eq!(film.width, 109.0);
        let (last, before) = film.frames.split_last().unwrap();
        assert_eq!(before.iter().map(|frame| frame.ms).sum::<usize>(), 100);
        assert!(!last.tween && before.iter().all(|frame| frame.tween));
        assert_eq!(last.points[0][0], 100.0);
        let pictures = ["p.png", "q.png"].map(|name| (name.into(), Vec::new()));
        let json = film.json(&puppet, &pictures);
        assert!(!json.contains("loop") && json::parse(&json).is_ok());
    }

    #[test]
    fn on_the_spot_it_ends_where_it_starts() {
        let character = r#"{"skeleton":{"unit":100,"bones":[{"name":"body","at":[0,-50]}]},
            "pictures":{"p":"p.png"},"parts":[{"name":"p","picture":"p","bones":["body"],
            "joint":[0,0],"points":[0,0,9,0,0,9],"triangles":[0,1,2]}]}"#;
        let motion = r#"{"motion":{"ms":320,"loop":true,"travel":[1,-0.5],
            "root":[{"ms":0,"to":[0,0]}]}}"#;
        let (character, motion) = (Character::parse(character), Motion::parse(motion));
        let puppet = Puppet::new(character.unwrap(), motion.unwrap()).unwrap();
        let film = Film::new(&puppet, None).unwrap();
        let first = film.frames[0].points[0];
        for frame in &film.frames {
            let [x, y] = frame.points[0];
            assert!((x - first[0]).hypot(y - first[1]) < 0.02, "{x}, {y}");
        }
    }
}
