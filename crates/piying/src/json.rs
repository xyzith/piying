//! Reads JSON text. Stricter than most readers in one point: the same key twice
//! in an object is an error, since one of the two values would be lost silently.

use crate::Error;

#[derive(Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    /// In the order of the text.
    Object(Vec<(String, Json)>),
}

/// Deeper than any motion needs, and far from the end of the stack.
const DEPTH: usize = 64;

pub fn parse(text: &str) -> Result<Json, Error> {
    let mut parser = Parser { text, at: 0 };
    let value = parser.value(0)?;
    parser.space();
    if parser.at < text.len() {
        return Err(parser.error("expected the end"));
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    /// Always between two characters.
    at: usize,
}

impl Parser<'_> {
    fn error(&self, what: &str) -> Error {
        let before = &self.text[..self.at];
        let line = before.matches('\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[start..].chars().count() + 1;
        Error(format!("line {line}, column {column}: {what}"))
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, token: &str) -> bool {
        let found = self.text[self.at..].starts_with(token);
        if found {
            self.at += token.len();
        }
        found
    }

    fn value(&mut self, depth: usize) -> Result<Json, Error> {
        if depth > DEPTH {
            return Err(self.error("nested too deep"));
        }
        self.space();
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => Ok(Json::String(self.string()?)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ if self.eat("true") => Ok(Json::Bool(true)),
            _ if self.eat("false") => Ok(Json::Bool(false)),
            _ if self.eat("null") => Ok(Json::Null),
            _ => Err(self.error("expected a value")),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, Error> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.eat("]") {
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.space();
            if self.eat("]") {
                return Ok(Json::Array(items));
            }
            if !self.eat(",") {
                return Err(self.error("expected , or ]"));
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, Error> {
        self.at += 1;
        let mut fields: Vec<(String, Json)> = Vec::new();
        self.space();
        if self.eat("}") {
            return Ok(Json::Object(fields));
        }
        loop {
            self.space();
            if self.peek() != Some(b'"') {
                return Err(self.error("expected a key in quotes"));
            }
            let start = self.at;
            let key = self.string()?;
            if fields.iter().any(|(k, _)| *k == key) {
                self.at = start;
                return Err(self.error(&format!("the key {key:?} is here twice")));
            }
            self.space();
            if !self.eat(":") {
                return Err(self.error("expected :"));
            }
            fields.push((key, self.value(depth + 1)?));
            self.space();
            if self.eat("}") {
                return Ok(Json::Object(fields));
            }
            if !self.eat(",") {
                return Err(self.error("expected , or }"));
            }
        }
    }

    fn digits(&mut self) -> Result<(), Error> {
        if !matches!(self.peek(), Some(b'0'..=b'9')) {
            return Err(self.error("expected a digit"));
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json, Error> {
        let start = self.at;
        self.eat("-");
        // No digit may follow a leading 0; the caller then finds one it does not expect.
        if !self.eat("0") {
            self.digits()?;
        }
        if self.eat(".") {
            self.digits()?;
        }
        if self.eat("e") || self.eat("E") {
            let _ = self.eat("+") || self.eat("-");
            self.digits()?;
        }
        let number = self.text[start..self.at].parse();
        Ok(Json::Number(number.expect("JSON numbers are Rust numbers")))
    }

    fn string(&mut self) -> Result<String, Error> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.text[self.at..].chars().next() else {
                return Err(self.error("the text ends inside quotes"));
            };
            match c {
                '"' => {
                    self.at += 1;
                    return Ok(out);
                }
                '\\' => out.push(self.escape()?),
                '\0'..='\x1f' => return Err(self.error("a control character inside quotes")),
                _ => {
                    self.at += c.len_utf8();
                    out.push(c);
                }
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        for (token, c) in [
            ("\\\"", '"'),
            ("\\\\", '\\'),
            ("\\/", '/'),
            ("\\b", '\x08'),
            ("\\f", '\x0c'),
            ("\\n", '\n'),
            ("\\r", '\r'),
            ("\\t", '\t'),
        ] {
            if self.eat(token) {
                return Ok(c);
            }
        }
        let start = self.at;
        let mut units = vec![self.unit()];
        // A character beyond 16 bits is written as two units.
        if let Some(0xd800..=0xdbff) = units[0] {
            units.push(self.unit());
        }
        let units: Option<Vec<u16>> = units.into_iter().collect();
        let c = units.and_then(|u| char::decode_utf16(u).next()?.ok());
        c.ok_or_else(|| {
            self.at = start;
            self.error("not an escape JSON knows")
        })
    }

    /// The 16 bits of `\uXXXX`.
    fn unit(&mut self) -> Option<u16> {
        let digits = self.text[self.at..].strip_prefix("\\u")?.get(..4)?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at += 6;
        u16::from_str_radix(digits, 16).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(text: &str) -> String {
        parse(text).unwrap_err().to_string()
    }

    #[test]
    fn reads_every_kind_of_value() {
        let json = parse(
            r#" {"a": [1, -2.5e1, 0], "b": {"c": null, "d": true}, "e": "x\n\u00e9\ud83d\ude00"} "#,
        );
        let object = |fields: Vec<(&str, Json)>| {
            Json::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
        };
        assert_eq!(
            json.unwrap(),
            object(vec![
                ("a", Json::Array([1.0, -25.0, 0.0].map(Json::Number).into())),
                (
                    "b",
                    object(vec![("c", Json::Null), ("d", Json::Bool(true))])
                ),
                ("e", Json::String("x\né😀".into())),
            ])
        );
    }

    #[test]
    fn says_where_the_text_is_wrong() {
        assert_eq!(message(""), "line 1, column 1: expected a value");
        assert_eq!(
            message("{\n  \"é\": ,}"),
            "line 2, column 8: expected a value"
        );
        assert_eq!(message("[1 2]"), "line 1, column 4: expected , or ]");
        assert_eq!(message("[01]"), "line 1, column 3: expected , or ]");
        assert_eq!(message("[1,]"), "line 1, column 4: expected a value");
        assert_eq!(message("1 1"), "line 1, column 3: expected the end");
        assert_eq!(
            message(r#"{"a":1,"a":2}"#),
            "line 1, column 8: the key \"a\" is here twice"
        );
        assert_eq!(
            message(r#""\ud83d""#),
            "line 1, column 2: not an escape JSON knows"
        );
        assert_eq!(
            message(r#""\u+123""#),
            "line 1, column 2: not an escape JSON knows"
        );
        assert!(message("\"a").contains("ends inside quotes"));
        assert!(message(&"[".repeat(100_000)).contains("nested too deep"));
    }
}
