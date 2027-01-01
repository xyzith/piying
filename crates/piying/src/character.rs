use crate::read::{self, Field};
use crate::{Error, json};

/// A skeleton and the parts that hang on it.
#[derive(Clone, Debug)]
pub struct Character {
    pub(crate) unit: f64,
    pub(crate) bones: Vec<Bone>,
    pictures: Vec<Picture>,
    pub(crate) parts: Vec<Part>,
}

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    /// Its number; always smaller than this bone's own.
    pub parent: Option<usize>,
    /// Where its joint is, in the parent's space.
    pub at: [f64; 2],
    /// Its angle at rest against the parent, in degrees.
    pub angle: f64,
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub name: String,
    /// A plain file name, without a folder.
    pub file: String,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    /// The number of its picture.
    pub picture: usize,
    /// The number of the bone it is fixed to.
    pub bone: usize,
    /// Where that bone's joint is on the picture.
    pub joint: [f64; 2],
    pub bend: Option<Bend>,
    /// The points of the mesh on the picture, in its px.
    pub points: Vec<[f64; 2]>,
    /// Three numbers of points each.
    pub triangles: Vec<[u16; 3]>,
}

/// How a part goes along with a second bone, which hangs on its first.
#[derive(Clone, Debug)]
pub struct Bend {
    /// The number of the second bone.
    pub bone: usize,
    /// How long the stretch is in which the part bends.
    pub length: f64,
}

impl Character {
    /// Reads a character (docs/format.md); skips a motion in the same file.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let json = json::parse(text)?;
        let file = read::file(&json)?;
        let skeleton = file.need("skeleton")?.object(&["unit", "bones"])?;
        let unit = skeleton.need("unit")?.positive()?;
        let mut bones: Vec<Bone> = Vec::new();
        let list = skeleton.need("bones")?.some()?;
        for field in &list {
            bones.push(bone(field, &bones, &list)?);
        }
        let mut pictures = Vec::new();
        for (name, field) in file.need("pictures")?.entries()?.named() {
            let file = field.string()?;
            if matches!(file, "" | "." | "..") || file.contains(['/', '\\']) {
                return Err(field.error("expected a file name without a folder"));
            }
            pictures.push(Picture {
                name: name.into(),
                file: file.into(),
            });
        }
        let mut parts: Vec<Part> = Vec::new();
        for field in file.need("parts")?.some()? {
            parts.push(part(&field, &parts, &pictures, &bones)?);
        }
        Ok(Self {
            unit,
            bones,
            pictures,
            parts,
        })
    }

    /// How many px one unit of a motion's `root` and `travel` is.
    pub fn unit(&self) -> f64 {
        self.unit
    }

    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    pub fn pictures(&self) -> &[Picture] {
        &self.pictures
    }

    /// From back to front, unless the motion changes that.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }
}

/// A name none of the `others` has.
fn new_name<'n>(field: &Field, mut others: impl Iterator<Item = &'n str>) -> Result<String, Error> {
    let name = field.string()?;
    if others.any(|other| other == name) {
        return Err(field.error(format_args!("the name {name:?} is used twice")));
    }
    Ok(name.into())
}

fn bone(field: &Field, before: &[Bone], all: &[Field]) -> Result<Bone, Error> {
    let bone = field.object(&["name", "parent", "at", "angle"])?;
    let names = || before.iter().map(|b| b.name.as_str());
    let parent = bone.get("parent").map(|parent| {
        parent.one_of("bone", names()).map_err(|missing| {
            let wanted = parent.string();
            let later = all.iter().any(|other| {
                let name = other.entries().ok().and_then(|o| o.get("name"));
                name.is_some_and(|name| name.string() == wanted)
            });
            match wanted {
                Ok(name) if later => parent.error(format_args!(
                    "the bone {name:?} has to stand before this one"
                )),
                _ => missing,
            }
        })
    });
    Ok(Bone {
        name: new_name(&bone.need("name")?, names())?,
        parent: parent.transpose()?,
        at: bone.need("at")?.pair()?,
        angle: bone.get("angle").map_or(Ok(0.0), |a| a.number())?,
    })
}

fn part(
    field: &Field,
    before: &[Part],
    pictures: &[Picture],
    bones: &[Bone],
) -> Result<Part, Error> {
    let part = field.object(&[
        "name",
        "picture",
        "bones",
        "joint",
        "bend",
        "points",
        "triangles",
    ])?;
    let name = new_name(&part.need("name")?, before.iter().map(|p| p.name.as_str()))?;
    let picture = part
        .need("picture")?
        .one_of("picture", pictures.iter().map(|p| p.name.as_str()))?;

    let on = part.need("bones")?;
    let numbers: Vec<usize> = on
        .list()?
        .iter()
        .map(|b| b.one_of("bone", bones.iter().map(|b| b.name.as_str())))
        .collect::<Result<_, _>>()?;
    let (bone, second) = match numbers[..] {
        [bone] => (bone, None),
        [bone, second] => (bone, Some(second)),
        _ => return Err(on.error("expected one or two bones")),
    };
    let bend = match second {
        Some(second) => {
            let name = |i: usize| &bones[i].name;
            if bones[second].parent != Some(bone) {
                return Err(on.error(format_args!(
                    "{:?} does not hang on {:?}",
                    name(second),
                    name(bone)
                )));
            }
            if bones[second].at == [0.0, 0.0] {
                return Err(on.error(format_args!(
                    "{:?} has its joint at that of {:?}, so the limb has no direction",
                    name(second),
                    name(bone)
                )));
            }
            Some(Bend {
                bone: second,
                length: part.need("bend")?.positive()?,
            })
        }
        None => match part.get("bend") {
            Some(bend) => return Err(bend.error("only a part with two bones bends")),
            None => None,
        },
    };

    let (points, triangles) = mesh(&part.need("points")?, &part.need("triangles")?)?;
    Ok(Part {
        name,
        picture,
        bone,
        joint: part.need("joint")?.pair()?,
        bend,
        points,
        triangles,
    })
}

type Mesh = (Vec<[f64; 2]>, Vec<[u16; 3]>);

fn mesh(points: &Field, triangles: &Field) -> Result<Mesh, Error> {
    let numbers = numbers(points, |n| n.number())?;
    let (pairs, []) = numbers.as_chunks::<2>() else {
        return Err(points.error("expected x and y of every point, an even count of numbers"));
    };
    if !(3..=65535).contains(&pairs.len()) {
        return Err(points.error("expected 3 to 65535 points"));
    }
    let corners = self::numbers(triangles, |corner| {
        let n = corner.number()?;
        if n.fract() != 0.0 || n < 0.0 || n >= pairs.len() as f64 {
            return Err(corner.error(format_args!("there is no point {n}")));
        }
        Ok(n as u16)
    })?;
    match corners.as_chunks::<3>() {
        (threes, []) if !threes.is_empty() => Ok((pairs.to_vec(), threes.to_vec())),
        _ => Err(triangles.error("expected three numbers for every triangle, at least one")),
    }
}

fn numbers<T>(field: &Field, read: impl Fn(&Field) -> Result<T, Error>) -> Result<Vec<T>, Error> {
    field.list()?.iter().map(read).collect()
}
