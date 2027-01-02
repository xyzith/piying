//! 2D characters made of flat pieces on a skeleton: a [`Character`] and a
//! [`Motion`] (docs/format.md) make a [`Puppet`], which says for any time where
//! every point of every part is and which part is in front.
//!
//! It touches no screen, file or clock, so a game and a web page can share it.

mod character;
pub mod json;
mod motion;
mod puppet;
pub mod read;
mod skirt;
mod soft;

pub use character::{Bend, Bone, Character, Part, Picture, Shape};
pub use motion::{Motion, Move, Values};
pub use puppet::{Pose, Puppet, Trail};
pub use skirt::Skirt;
pub use soft::Soft;

/// What is wrong with the data, with the field it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}
