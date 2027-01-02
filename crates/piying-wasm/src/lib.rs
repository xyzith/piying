//! What the web player (web/src/wasm.ts) calls. Numbers and addresses only, so
//! that it needs no generated code on the page's side.

use piying::{Character, Motion, Pose, Puppet, Trail};

pub struct Loaded {
    puppet: Option<Puppet>,
    /// Why there is no puppet; empty when there is one.
    message: String,
    pose: Pose,
    trail: Trail,
}

/// Memory for a text that is then given to `load`.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Loads a character and a motion, and frees both texts.
///
/// # Safety
/// Each text is UTF-8 in memory from `alloc` of exactly that length, used once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(
    character: *mut u8,
    character_len: usize,
    motion: *mut u8,
    motion_len: usize,
) -> *mut Loaded {
    let text = |at, len| {
        // SAFETY: promised by the caller.
        let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len)) };
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let (character, motion) = (text(character, character_len), text(motion, motion_len));
    let loaded = Character::parse(&character)
        .and_then(|character| Puppet::new(character, Motion::parse(&motion)?));
    let (puppet, message) = match loaded {
        Ok(puppet) => (Some(puppet), String::new()),
        Err(error) => (None, error.to_string()),
    };
    Box::into_raw(Box::new(Loaded {
        puppet,
        message,
        pose: Pose::default(),
        trail: Trail::default(),
    }))
}

/// # Safety
/// `loaded` is from `load` and not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unload(loaded: *mut Loaded) {
    // SAFETY: promised by the caller.
    drop(unsafe { Box::from_raw(loaded) });
}

/// Works out the pose at `ms`; the functions below then say where it is in
/// memory, until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn pose(loaded: &mut Loaded, ms: f64) {
    if let Some(puppet) = &loaded.puppet {
        puppet.pose(ms, &mut loaded.pose);
    }
}

/// Works out the places the blurred parts come from at `ms`.
#[unsafe(no_mangle)]
pub extern "C" fn trail(loaded: &mut Loaded, ms: f64) {
    if let Some(puppet) = &loaded.puppet {
        puppet.trail(ms, &mut loaded.trail);
    }
}

macro_rules! list {
    ($at:ident, $len:ident, $($field:ident).+, $item:ty) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $at(loaded: &Loaded) -> *const $item {
            loaded.$($field).+.as_ptr()
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn $len(loaded: &Loaded) -> usize {
            loaded.$($field).+.len()
        }
    };
}
list!(message_at, message_len, message, u8);
list!(points_at, points_len, pose.points, [f32; 2]);
list!(joints_at, joints_len, pose.joints, [f32; 2]);
list!(order_at, order_len, pose.order, u32);
list!(trail_parts_at, trail_parts_len, trail.parts, u32);
list!(trail_points_at, trail_points_len, trail.points, [f32; 2]);

/// x and y.
#[unsafe(no_mangle)]
pub extern "C" fn root_at(loaded: &Loaded) -> *const f64 {
    loaded.pose.root.as_ptr()
}
