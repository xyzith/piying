//! Takes values out of JSON; every error names the field.

use crate::Error;
use crate::json::Json;

/// A value and where it stands, such as `skeleton.bones[2].at`.
pub struct Field<'a> {
    path: String,
    value: &'a Json,
}

/// The fields of an object.
pub struct Object<'a> {
    path: String,
    fields: &'a [(String, Json)],
}

const LIMIT: f64 = 1e6;

/// The fields a file may have at its top: a character's, a motion's, or both.
const FILE: [&str; 4] = ["skeleton", "pictures", "parts", "motion"];

pub(crate) fn file(json: &Json) -> Result<Object<'_>, Error> {
    Field::whole(json).object(&FILE)
}

impl<'a> Field<'a> {
    /// All of a file.
    pub fn whole(json: &'a Json) -> Self {
        Self {
            path: String::new(),
            value: json,
        }
    }

    pub fn error(&self, what: impl std::fmt::Display) -> Error {
        match self.path.as_str() {
            "" => Error(format!("the file: {what}")),
            path => Error(format!("{path}: {what}")),
        }
    }

    /// An object that may have only the fields in `known`.
    pub fn object(&self, known: &[&str]) -> Result<Object<'a>, Error> {
        let object = self.entries()?;
        for (name, field) in object.named() {
            if !known.contains(&name) {
                return Err(field.error("there is no such field"));
            }
        }
        Ok(object)
    }

    /// An object whose keys are names of the file's own.
    pub fn entries(&self) -> Result<Object<'a>, Error> {
        match self.value {
            Json::Object(fields) => Ok(Object {
                path: self.path.clone(),
                fields,
            }),
            _ => Err(self.error("expected an object {…}")),
        }
    }

    pub fn list(&self) -> Result<Vec<Field<'a>>, Error> {
        let Json::Array(items) = self.value else {
            return Err(self.error("expected a list […]"));
        };
        let field = |(i, value)| Field {
            path: format!("{}[{i}]", self.path),
            value,
        };
        Ok(items.iter().enumerate().map(field).collect())
    }

    /// A list that is not empty.
    pub fn some(&self) -> Result<Vec<Field<'a>>, Error> {
        match self.list()? {
            list if list.is_empty() => Err(self.error("expected at least one")),
            list => Ok(list),
        }
    }

    pub fn number(&self) -> Result<f64, Error> {
        match *self.value {
            Json::Number(n) if n.abs() <= LIMIT => Ok(n),
            Json::Number(_) => Err(self.error(format_args!("expected at most {LIMIT} either way"))),
            _ => Err(self.error("expected a number")),
        }
    }

    pub fn positive(&self) -> Result<f64, Error> {
        match self.number()? {
            n if n > 0.0 => Ok(n),
            _ => Err(self.error("expected more than 0")),
        }
    }

    pub fn pair(&self) -> Result<[f64; 2], Error> {
        match self.list()?.as_slice() {
            [x, y] => Ok([x.number()?, y.number()?]),
            _ => Err(self.error("expected two numbers [x, y]")),
        }
    }

    pub fn bool(&self) -> Result<bool, Error> {
        match *self.value {
            Json::Bool(b) => Ok(b),
            _ => Err(self.error("expected true or false")),
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self.value, Json::Null)
    }

    pub fn string(&self) -> Result<&'a str, Error> {
        match self.value {
            Json::String(s) => Ok(s),
            _ => Err(self.error("expected a text in quotes")),
        }
    }

    /// The place in `names` of the name that stands here.
    pub fn one_of<'n>(
        &self,
        what: &str,
        mut names: impl Iterator<Item = &'n str>,
    ) -> Result<usize, Error> {
        let name = self.string()?;
        names
            .position(|n| n == name)
            .ok_or_else(|| self.error(format_args!("there is no {what} {name:?}")))
    }
}

impl<'a> Object<'a> {
    fn path_of(&self, name: &str) -> String {
        match self.path.as_str() {
            "" => name.into(),
            path => format!("{path}.{name}"),
        }
    }

    pub fn get(&self, name: &str) -> Option<Field<'a>> {
        let (_, value) = self.fields.iter().find(|(key, _)| key == name)?;
        Some(Field {
            path: self.path_of(name),
            value,
        })
    }

    pub fn need(&self, name: &str) -> Result<Field<'a>, Error> {
        self.get(name)
            .ok_or_else(|| Error(format!("{}: it is missing", self.path_of(name))))
    }

    pub fn named(&self) -> impl Iterator<Item = (&'a str, Field<'a>)> {
        self.fields.iter().map(|(name, value)| {
            let path = self.path_of(name);
            (name.as_str(), Field { path, value })
        })
    }
}
