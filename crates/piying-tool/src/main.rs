//! Makes runs, walks and movements that play once for piying's characters, and what belongs to them: docs/tool.md.

mod check;
mod cut;
mod gait;
mod legs;
mod numbers;
mod pose;
mod poses;
mod shadow;
mod text;
mod ticket;

use std::fmt::{Display, Write};
use std::path::Path;
use std::process::ExitCode;

use piying::{Character, Error, Motion, Puppet};

use numbers::Numbers;
use poses::Poses;

const USAGE: &str = "\
piying-tool move CHARACTER.json NUMBERS.json [-o MOTION.json]
piying-tool pose CHARACTER.json POSES.json [-o MOTION.json]
piying-tool check CHARACTER.json MOTION.json [--poses POSES.json]
piying-tool shadow CHARACTER.json MOTION.json [-o SHADOW.json]
piying-tool cut PICTURE -o PIECE.png [--far FAR.png] [--shade 0.68] [--scale 1]
piying-tool ticket CHARACTER.json MOTION.json -o FOLDER/NAME.json [--across WIDTH]

What each does: docs/tool.md in https://github.com/xyzith/piying
";

/// Why nothing was made, for the user.
#[derive(Debug)]
pub struct Failure(pub String);

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Self(why)
    }
}

impl From<Error> for Failure {
    fn from(why: Error) -> Self {
        Self(why.to_string())
    }
}

/// The error of something that belongs to a file, with the file.
fn of_file<E: Display>(path: &str) -> impl Fn(E) -> Failure {
    move |why| Failure(format!("{path}: {why}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(Failure(why)) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Does what the arguments say; gives what is to be printed.
fn run(args: &[String]) -> Result<String, Failure> {
    let Some((command, rest)) = args.split_first() else {
        return Err(Failure(USAGE.into()));
    };
    match command.as_str() {
        "move" => {
            let args = Args::read(rest, &["-o"])?;
            let [character, numbers] = args.files()?;
            let character = character_of(character)?;
            let numbers = Numbers::parse(&text_of(numbers)?).map_err(of_file(numbers))?;
            args.put(gait::make(&character, &numbers)?)
        }
        "pose" => {
            let args = Args::read(rest, &["-o"])?;
            let [character, path] = args.files()?;
            let character = character_of(character)?;
            let poses = poses_of(path)?;
            let folder = Path::new(path).parent().unwrap_or(Path::new(""));
            let mut motions = Vec::new();
            for (name, file) in &poses.motions {
                let file = folder.join(file);
                let file = file.to_string_lossy();
                args.keeps(&file)?;
                let named = |Failure(why)| Failure(format!("{path}: motions.{name}: {why}"));
                motions.push(puppet_with(character.clone(), &file).map_err(named)?);
            }
            args.put(pose::make(&character, &poses, &motions)?)
        }
        "check" => {
            let args = Args::read(rest, &["--poses"])?;
            let (puppet, legs) = puppet_of(args.files()?)?;
            let poses = args.get("--poses").map(|path| {
                let poses = poses_of(path)?;
                let end = poses.end();
                if puppet.motion().loops() || puppet.motion().ms() != end {
                    return Err(Failure(format!(
                        "{path}: the motion was not made from these poses: it is not one that \
                         plays once and ends at {end} ms"
                    )));
                }
                Ok(poses)
            });
            let poses = poses.transpose()?;
            let samples = check::samples(&puppet, &legs, poses.as_ref());
            check::problems(&puppet, &legs, &samples, poses.as_ref())?;
            Ok(check::lines(&samples))
        }
        "shadow" => {
            let args = Args::read(rest, &["-o"])?;
            let (puppet, legs) = puppet_of(args.files()?)?;
            let samples = check::samples(&puppet, &legs, None);
            args.put(shadow::make(&puppet, &legs, &samples))
        }
        "cut" => {
            let args = Args::read(rest, &["-o", "--far", "--shade", "--scale"])?;
            let [picture] = args.files()?;
            let out = args.need("-o")?;
            let shade = args.number("--shade", 0.0, 1.0)?.unwrap_or(0.68);
            let scale = args.number("--scale", 0.01, 10.0)?.unwrap_or(1.0);
            let piece = cut::piece(Path::new(picture)).map_err(of_file(picture))?;
            let piece = cut::scaled(piece, scale);
            let mut pngs = vec![(out, cut::png(&piece)?)];
            if let Some(far) = args.get("--far") {
                pngs.push((far, cut::png(&cut::darker(piece, shade))?));
            }
            for (path, png) in pngs {
                write(path, &png)?;
            }
            Ok(String::new())
        }
        "ticket" => {
            let args = Args::read(rest, &["-o", "--across"])?;
            let files: [&str; 2] = args.files()?;
            let out = Path::new(args.need("-o")?);
            let across = args.number("--across", 1.0, ticket::SIDE)?;
            if across.is_some_and(|width| width.fract() != 0.0) {
                return Err(Failure("--across: expected a whole number of px".into()));
            }
            let (puppet, _) = puppet_of(files)?;
            let folder = Path::new(files[0]).parent().unwrap_or(Path::new(""));
            ticket::make(&puppet, folder, out, across)
        }
        "help" | "--help" | "-h" => Ok(USAGE.into()),
        _ => Err(Failure(format!("there is no command {command:?}\n{USAGE}"))),
    }
}

/// What stands behind a command.
struct Args<'a> {
    files: Vec<&'a str>,
    options: Vec<(&'a str, &'a str)>,
}

impl<'a> Args<'a> {
    fn read(args: &'a [String], known: &[&str]) -> Result<Self, Failure> {
        let mut read = Self {
            files: Vec::new(),
            options: Vec::new(),
        };
        let mut args = args.iter().map(String::as_str);
        while let Some(arg) = args.next() {
            if !arg.starts_with('-') {
                read.files.push(arg);
                continue;
            }
            if !known.contains(&arg) {
                return Err(Failure(format!("there is no option {arg} here\n{USAGE}")));
            }
            if read.get(arg).is_some() {
                return Err(Failure(format!("{arg} is here twice")));
            }
            let value = args.next();
            let value = value.ok_or_else(|| Failure(format!("{arg}: its value is missing")))?;
            read.options.push((arg, value));
        }
        Ok(read)
    }

    fn files<const N: usize>(&self) -> Result<[&'a str; N], Failure> {
        for file in &self.files {
            self.keeps(file)?;
        }
        let wrong = |_| Failure(format!("expected {N} file(s)\n{USAGE}"));
        self.files.as_slice().try_into().map_err(wrong)
    }

    /// An error if an option would write over a file that is read.
    fn keeps(&self, file: &str) -> Result<(), Failure> {
        let real = |path: &str| Path::new(path).canonicalize().ok();
        for option in ["-o", "--far"] {
            if let Some(out) = self.get(option)
                && real(out).is_some_and(|out| real(file) == Some(out))
            {
                return Err(Failure(format!(
                    "{option}: {out} is read here; write to another file"
                )));
            }
        }
        Ok(())
    }

    fn get(&self, option: &str) -> Option<&'a str> {
        let (_, value) = self.options.iter().find(|(name, _)| *name == option)?;
        Some(value)
    }

    fn need(&self, option: &str) -> Result<&'a str, Failure> {
        let missing = || Failure(format!("{option} is missing\n{USAGE}"));
        self.get(option).ok_or_else(missing)
    }

    fn number(&self, option: &str, least: f64, most: f64) -> Result<Option<f64>, Failure> {
        let Some(text) = self.get(option) else {
            return Ok(None);
        };
        match text.parse() {
            Ok(n) if (least..=most).contains(&n) => Ok(Some(n)),
            _ => Err(Failure(format!(
                "{option}: expected a number from {least} to {most}"
            ))),
        }
    }

    /// Writes a text to `-o`; without it, it is to be printed.
    fn put(&self, text: String) -> Result<String, Failure> {
        match self.get("-o") {
            Some(path) => write(path, text.as_bytes()).map(|()| String::new()),
            None => Ok(text),
        }
    }
}

fn text_of(path: &str) -> Result<String, Failure> {
    std::fs::read_to_string(path).map_err(of_file(path))
}

fn write(path: impl AsRef<Path>, bytes: &[u8]) -> Result<(), Failure> {
    let path = path.as_ref();
    std::fs::write(path, bytes).map_err(of_file(&path.to_string_lossy()))
}

fn character_of(path: &str) -> Result<Character, Failure> {
    Character::parse(&text_of(path)?).map_err(of_file(path))
}

fn puppet_of([character, motion]: [&str; 2]) -> Result<(Puppet, [legs::Leg; 2]), Failure> {
    let character = character_of(character)?;
    let legs = legs::find(&character)?;
    Ok((puppet_with(character, motion)?, legs))
}

fn puppet_with(character: Character, motion: &str) -> Result<Puppet, Failure> {
    let moves = Motion::parse(&text_of(motion)?).map_err(of_file(motion))?;
    Puppet::new(character, moves).map_err(of_file(motion))
}

fn poses_of(path: &str) -> Result<Poses, Failure> {
    Poses::parse(&text_of(path)?).map_err(of_file(path))
}

/// A text as JSON has it.
fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            // Writing into a String does not fail.
            '\0'..='\x1f' => write!(out, "\\u{:04x}", c as u32).unwrap_or_default(),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn round(v: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    // Not -0.
    (v * scale).round() / scale + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_as_json_does() {
        let text = "a\"\\\n é";
        let json = piying::json::parse(&quoted(text)).unwrap();
        assert_eq!(json, piying::json::Json::String(text.into()));
    }

    #[test]
    fn does_not_write_over_what_it_reads() {
        let read = |args: [&str; 3]| {
            let args = args.map(String::from);
            Args::read(&args, &["-o", "--far"]).and_then(|args| args.files::<1>().map(|_| ()))
        };
        for option in ["-o", "--far"] {
            let Err(Failure(message)) = read(["Cargo.toml", option, "src/../Cargo.toml"]) else {
                panic!("{option}");
            };
            assert!(message.starts_with(option), "{message}");
        }
        assert!(read(["Cargo.toml", "-o", "new.toml"]).is_ok());
    }

    #[test]
    fn says_what_is_wrong_with_the_arguments() {
        let message = |args: &str| {
            let args: Vec<String> = args.split(' ').map(String::from).collect();
            run(&args).unwrap_err().0
        };
        assert!(message("dance").starts_with("there is no command \"dance\""));
        assert!(message("move a b --far c").starts_with("there is no option --far here"));
        assert!(message("move a").starts_with("expected 2 file(s)"));
        assert!(message("cut a").starts_with("-o is missing"));
        assert_eq!(message("move a b -o"), "-o: its value is missing");
        assert_eq!(
            message("cut a -o b --shade dark"),
            "--shade: expected a number from 0 to 1"
        );
    }
}
