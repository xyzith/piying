//! The library as a program uses it: text in, poses out.

use piying::{Character, Motion, Pose, Puppet};

/// Three bones in a line downwards; a leg that bends, a foot and a body.
const CHARACTER: &str = r#"{
  "skeleton": { "unit": 100, "bones": [
    { "name": "hip", "at": [0, -200] },
    { "name": "thigh", "parent": "hip", "at": [0, 0] },
    { "name": "shin", "parent": "thigh", "at": [0, 100] }
  ] },
  "pictures": { "leg": "leg.png", "body": "body.png" },
  "parts": [
    { "name": "leg", "picture": "leg", "bones": ["thigh", "shin"], "bend": 40, "joint": [10, 0],
      "points": [0, 0, 20, 0, 0, 100, 20, 100, 0, 200, 20, 200, 10, 110],
      "triangles": [0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4] },
    { "name": "foot", "picture": "body", "bones": ["shin"], "joint": [0, -100],
      "points": [0, 0, 1, 0, 0, 1], "triangles": [0, 1, 2] },
    { "name": "body", "picture": "body", "bones": ["hip"], "joint": [0, 0],
      "points": [0, 0, 1, 0, 0, 1], "triangles": [0, 1, 2] }
  ]
}"#;

fn motion(fields: &str) -> String {
    format!(r#"{{ "motion": {{ "ms": 1000, {fields} }} }}"#)
}

fn puppet(motion_fields: &str) -> Puppet {
    let motion = Motion::parse(&motion(motion_fields)).unwrap();
    Puppet::new(Character::parse(CHARACTER).unwrap(), motion).unwrap()
}

fn pose(puppet: &Puppet, ms: f64) -> Pose {
    let mut pose = Pose::default();
    puppet.pose(ms, &mut pose);
    pose
}

#[track_caller]
fn near(a: [f32; 2], b: [f32; 2]) {
    assert!(
        (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3,
        "{a:?} is not {b:?}"
    );
}

#[test]
fn a_bone_turns_all_that_hangs_on_it() {
    // A quarter turn clockwise: what hung down points to the left.
    let pose = pose(
        &puppet(r#""bones": { "thigh": [{ "ms": 0, "angle": 90 }] }"#),
        0.0,
    );
    near(pose.joints[0], [0.0, -200.0]);
    near(pose.joints[2], [-100.0, -200.0]);
    let foot = 7;
    near(pose.points[foot], [-200.0, -200.0]);
    near(pose.points[foot + 1], [-200.0, -199.0]);
}

#[test]
fn a_straight_limb_is_as_on_its_picture() {
    let pose = pose(&puppet(r#""loop": false"#), 0.0);
    for (point, [x, y]) in pose.points.iter().zip([
        [0.0, 0.0],
        [20.0, 0.0],
        [0.0, 100.0],
        [20.0, 100.0],
        [0.0, 200.0],
        [20.0, 200.0],
        [10.0, 110.0],
    ]) {
        near(*point, [x - 10.0, y - 200.0]);
    }
}

#[test]
fn a_bent_limb_is_an_arc_between_its_halves() {
    let pose = pose(
        &puppet(r#""bones": { "shin": [{ "ms": 0, "angle": 90 }] }"#),
        0.0,
    );
    // The far end goes with the shin, which now points to the left.
    near(pose.points[4], [-100.0, -110.0]);
    near(pose.points[5], [-100.0, -90.0]);
    // The middle of the bend: on the arc of radius 20 around (-20, -120), 10 px to each side.
    let diagonal = std::f32::consts::FRAC_1_SQRT_2;
    near(
        pose.points[2],
        [-20.0 + 10.0 * diagonal, -120.0 + 10.0 * diagonal],
    );
    near(
        pose.points[3],
        [-20.0 + 30.0 * diagonal, -120.0 + 30.0 * diagonal],
    );
}

#[test]
fn the_bend_joins_both_halves_at_any_angle() {
    for angle in [-170, -90, -1, 0, 1, 45, 135, 179] {
        for end in [80.0, 120.0] {
            // Two points on either side of an end of the bend, and close to each other.
            let points = format!(
                r#""points": [3, {}, 3, {}, 20, 200]"#,
                end - 1e-4,
                end + 1e-4
            );
            let character = CHARACTER
                .replace(
                    r#""points": [0, 0, 20, 0, 0, 100, 20, 100, 0, 200, 20, 200, 10, 110]"#,
                    &points,
                )
                .replace("[0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4]", "[0, 1, 2]");
            let motion = motion(&format!(
                r#""bones": {{ "shin": [{{ "ms": 0, "angle": {angle} }}] }}"#
            ));
            let puppet = Puppet::new(
                Character::parse(&character).unwrap(),
                Motion::parse(&motion).unwrap(),
            );
            let pose = pose(&puppet.unwrap(), 0.0);
            near(pose.points[0], pose.points[1]);
        }
    }
}

#[test]
fn angles_at_rest_add_to_those_of_the_motion() {
    let character = CHARACTER.replace(
        r#""parent": "hip", "at": [0, 0]"#,
        r#""parent": "hip", "at": [0, 0], "angle": 60"#,
    );
    let motion = motion(r#""bones": { "thigh": [{ "ms": 0, "angle": 30 }] }"#);
    let puppet = Puppet::new(
        Character::parse(&character).unwrap(),
        Motion::parse(&motion).unwrap(),
    );
    near(pose(&puppet.unwrap(), 0.0).joints[2], [-100.0, -200.0]);
}

#[test]
fn keys_tween_hold_and_end() {
    let puppet = puppet(
        r#""root": [{ "ms": 200, "to": [0, 0] }, { "ms": 400, "to": [1, 2], "hold": true },
        { "ms": 800, "to": [3, 0] }]"#,
    );
    for (ms, root) in [
        (-5.0, [0.0, 0.0]),
        (100.0, [0.0, 0.0]),
        (300.0, [50.0, 100.0]),
        (400.0, [100.0, 200.0]),
        (799.0, [100.0, 200.0]),
        (800.0, [300.0, 0.0]),
        (5000.0, [300.0, 0.0]),
        (f64::NAN, [0.0, 0.0]),
    ] {
        assert_eq!(pose(&puppet, ms).root, root, "at {ms}");
    }
}

#[test]
fn a_loop_goes_on_without_a_seam() {
    let puppet = puppet(
        r#""loop": true, "travel": [2, 0],
        "root": [{ "ms": 250, "to": [0.5, 0] }, { "ms": 750, "to": [1.5, 1] }]"#,
    );
    // From the last key to the first of the next round, which is 2 further.
    for (ms, root) in [
        (750.0, [150.0, 100.0]),
        (1000.0, [200.0, 50.0]),
        (1250.0, [250.0, 0.0]),
        (-250.0, [-50.0, 100.0]),
        (10_250.0, [2050.0, 0.0]),
    ] {
        assert_eq!(pose(&puppet, ms).root, root, "at {ms}");
    }
}

#[test]
fn parts_change_places_and_go_back() {
    let puppet = puppet(
        r#""loop": true, "order": [
        { "ms": 200, "moves": [{ "part": "leg", "over": "body" }, { "part": "foot", "over": "leg" }] },
        { "ms": 500, "moves": [{ "part": "body", "under": "leg" }] },
        { "ms": 700, "moves": [] }]"#,
    );
    for (ms, order) in [
        (0.0, [0, 1, 2]),
        (199.0, [0, 1, 2]),
        (200.0, [2, 0, 1]),
        (500.0, [2, 0, 1]),
        (700.0, [0, 1, 2]),
        (1000.0, [0, 1, 2]),
        (1200.0, [2, 0, 1]),
    ] {
        assert_eq!(pose(&puppet, ms).order, order, "at {ms}");
    }
}

#[test]
fn both_may_be_in_one_file() {
    let text = CHARACTER.trim_end().trim_end_matches('}').to_string()
        + r#", "motion": { "ms": 500, "loop": true } }"#;
    let puppet = Puppet::new(
        Character::parse(&text).unwrap(),
        Motion::parse(&text).unwrap(),
    );
    assert_eq!(puppet.unwrap().motion().ms(), 500.0);
}

#[test]
fn a_wrong_character_names_the_field() {
    for (from, to, message) in [
        (
            r#""unit": 100"#,
            r#""unit": 0"#,
            "skeleton.unit: expected more than 0",
        ),
        (r#""unit": 100,"#, "", "skeleton.unit: it is missing"),
        (
            r#""at": [0, 100]"#,
            r#""at": [0]"#,
            "skeleton.bones[2].at: expected two numbers [x, y]",
        ),
        (
            r#""at": [0, 100]"#,
            r#""at": [0, 1e999]"#,
            "skeleton.bones[2].at[1]: expected at most 1000000 either way",
        ),
        (
            r#""at": [0, 100]"#,
            r#""at": [0, 1], "size": 1"#,
            "skeleton.bones[2].size: there is no such field",
        ),
        (
            r#""parent": "thigh""#,
            r#""parent": "thigj""#,
            r#"skeleton.bones[2].parent: there is no bone "thigj""#,
        ),
        (
            r#""parent": "hip""#,
            r#""parent": "shin""#,
            r#"skeleton.bones[1].parent: the bone "shin" has to stand before this one"#,
        ),
        (
            r#""parent": "hip""#,
            r#""parent": "thigh""#,
            r#"skeleton.bones[1].parent: the bone "thigh" has to stand before this one"#,
        ),
        (
            r#""name": "shin""#,
            r#""name": "hip""#,
            r#"skeleton.bones[2].name: the name "hip" is used twice"#,
        ),
        (
            r#""leg.png""#,
            r#""../leg.png""#,
            "pictures.leg: expected a file name without a folder",
        ),
        (
            r#""picture": "leg""#,
            r#""picture": "arm""#,
            r#"parts[0].picture: there is no picture "arm""#,
        ),
        (
            r#""name": "foot""#,
            r#""name": "leg""#,
            r#"parts[1].name: the name "leg" is used twice"#,
        ),
        (
            r#"["shin"]"#,
            r#"["toe"]"#,
            r#"parts[1].bones[0]: there is no bone "toe""#,
        ),
        (
            r#"["shin"]"#,
            "[]",
            "parts[1].bones: expected at least one bone",
        ),
        (
            r#"["thigh", "shin"]"#,
            r#"["hip", "shin"]"#,
            r#"parts[0].bones[1]: "shin" does not hang on "hip""#,
        ),
        (
            r#"["thigh", "shin"]"#,
            r#"["hip", "thigh"]"#,
            r#"parts[0].bones: "thigh" has its joint at that of "hip", so the limb has no direction"#,
        ),
        (r#""bend": 40, "#, "", "parts[0].bend: it is missing"),
        (
            r#"["thigh", "shin"]"#,
            r#"["thigh"]"#,
            "parts[0].bend: only a part with two bones bends",
        ),
        (
            "10, 110]",
            "10]",
            "parts[0].points: expected x and y of every point, an even count of numbers",
        ),
        (
            "3, 5, 4]",
            "3, 7, 4]",
            "parts[0].triangles[10]: there is no point 7",
        ),
        (
            "3, 5, 4]",
            "3, 5]",
            "parts[0].triangles: expected three numbers for every triangle, at least one",
        ),
    ] {
        assert!(CHARACTER.contains(from), "{from}");
        let error = Character::parse(&CHARACTER.replacen(from, to, 1)).unwrap_err();
        assert_eq!(error.to_string(), message);
    }
    for (text, message) in [
        ("[]", "the file: expected an object {…}"),
        ("{}", "skeleton: it is missing"),
        (r#"{ "bones": [] }"#, "bones: there is no such field"),
    ] {
        assert_eq!(Character::parse(text).unwrap_err().to_string(), message);
    }
}

#[test]
fn a_wrong_motion_names_the_field() {
    for (fields, message) in [
        (
            r#""travel": [1, 0]"#,
            r#"motion.travel: only a motion with "loop": true travels"#,
        ),
        (r#""root": []"#, "motion.root: expected at least one"),
        (
            r#""root": [{ "ms": 0 }]"#,
            "motion.root[0].to: it is missing",
        ),
        (
            r#""bones": { "hip": [{ "ms": 5, "angle": 0 }, { "ms": 5, "angle": 0 }] }"#,
            "motion.bones.hip[1].ms: expected a later time than the one before",
        ),
        (
            r#""bones": { "hip": [{ "ms": 1001, "angle": 0 }] }"#,
            "motion.bones.hip[0].ms: the motion ends at 1000",
        ),
        (
            r#""loop": true, "bones": { "hip": [{ "ms": 1000, "angle": 0 }] }"#,
            "motion.bones.hip[0].ms: the end of a loop is the start of its next round",
        ),
        (
            r#""bones": { "hip": [{ "ms": 0, "angle": "0" }] }"#,
            "motion.bones.hip[0].angle: expected a number",
        ),
        (
            r#""bones": { "tail": [{ "ms": 0, "angle": 0 }] }"#,
            "motion.bones.tail: the character has no such bone",
        ),
        (
            r#""order": [{ "ms": 0, "moves": [{ "part": "leg" }] }]"#,
            "motion.order[0].moves[0]: expected one of over and under",
        ),
        (
            r#""order": [{ "ms": 0, "moves": [{ "part": "leg", "over": "leg" }] }]"#,
            "motion.order[0].moves[0].over: expected another part",
        ),
        (
            r#""order": [{ "ms": 0, "moves": [{ "part": "leg", "under": "arm" }] }]"#,
            r#"motion.order[0].moves[0].under: the character has no part "arm""#,
        ),
    ] {
        let character = Character::parse(CHARACTER).unwrap();
        let result = Motion::parse(&motion(fields)).and_then(|m| Puppet::new(character, m));
        assert_eq!(result.unwrap_err().to_string(), message);
    }
}
