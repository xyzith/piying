//! Skirts, soft parts, and what moves within a part or takes its place.

use piying::{Character, Motion, Pose, Puppet, Trail};

/// A body that leans with a skirt and a head on it, two legs without pictures, and a
/// tail of four bones.
const CHARACTER: &str = r#"{
  "skeleton": { "unit": 100, "bones": [
    { "name": "hip", "at": [0, -200] },
    { "name": "torso", "parent": "hip", "at": [0, 0] },
    { "name": "head", "parent": "torso", "at": [10, -80] },
    { "name": "arm", "parent": "torso", "at": [0, -60], "loose": { "shoulder": 0.5 } },
    { "name": "near", "parent": "hip", "at": [5, 0] },
    { "name": "far", "parent": "hip", "at": [-5, 0] },
    { "name": "tail_1", "parent": "hip", "at": [-10, 0], "angle": 60 },
    { "name": "tail_2", "parent": "tail_1", "at": [0, 30] },
    { "name": "tail_3", "parent": "tail_2", "at": [0, 30] },
    { "name": "tail_4", "parent": "tail_3", "at": [0, 30] }
  ] },
  "pictures": { "a": "a.png" },
  "parts": [
    { "name": "tail", "picture": "a", "bones": ["tail_1", "tail_2", "tail_3", "tail_4"],
      "joint": [10, 5], "tip": [10, 125],
      "points": [5, 5, 15, 5, 5, 50, 15, 50, 5, 90, 15, 90, 5, 125, 15, 125], "triangles": [0, 1, 2] },
    { "name": "torso", "picture": "a", "bones": ["torso"], "joint": [20, 80],
      "loose": { "shoulder": [0, 0, 1, -1] },
      "points": [0, 0, 40, 0, 0, 80, 40, 80], "triangles": [0, 1, 2] },
    { "name": "front", "picture": "a", "bones": ["torso"], "joint": [0, 0], "instead_of": "torso",
      "points": [0, 0, 1, 0, 0, 1], "triangles": [0, 1, 2] },
    { "name": "skirt", "picture": "a", "bones": ["torso"], "joint": [50, 10],
      "skirt": { "legs": ["near", "far"], "waist": [[30, 10], [70, 10]], "hem": [[10, 80], [90, 80]],
        "along": 50, "half": 15, "most": 50 },
      "points": [30, 10, 70, 10, 10, 80, 90, 80, 20, 45, 80, 45, 50, 80, 50, 0], "triangles": [0, 1, 2] },
    { "name": "head", "picture": "a", "bones": ["head"], "joint": [0, 0],
      "points": [0, 0, 10, 0, 0, 10], "triangles": [0, 1, 2] },
    { "name": "arm", "picture": "a", "bones": ["arm"], "joint": [0, 0],
      "points": [0, 0, 1, 0, 0, 1], "triangles": [0, 1, 2] }
  ]
}"#;

fn load(character: &str, motion: &str) -> Result<Puppet, String> {
    let motion = format!(r#"{{ "motion": {{ "ms": 1000, {motion} }} }}"#);
    let puppet = Character::parse(character)
        .and_then(|character| Puppet::new(character, Motion::parse(&motion)?));
    puppet.map_err(|error| error.to_string())
}

fn pose(motion: &str, ms: f64) -> Pose {
    let mut pose = Pose::default();
    load(CHARACTER, motion).unwrap().pose(ms, &mut pose);
    pose
}

/// The points of a part, and what it looks like in the order.
fn part<'p>(pose: &'p Pose, name: &str) -> &'p [[f32; 2]] {
    let character = Character::parse(CHARACTER).unwrap();
    let mut from = 0;
    for part in character.parts() {
        let to = from + part.points.len();
        if part.name == name {
            return &pose.points[from..to];
        }
        from = to;
    }
    panic!("there is no part {name}");
}

fn order(pose: &Pose) -> Vec<String> {
    let character = Character::parse(CHARACTER).unwrap();
    let name = |&n: &u32| character.parts()[n as usize].name.clone();
    pose.order.iter().map(name).collect()
}

fn angles(list: &[(&str, f64)]) -> String {
    let keys: Vec<_> = (list.iter())
        .map(|(bone, angle)| format!(r#""{bone}": [{{ "ms": 0, "angle": {angle} }}]"#))
        .collect();
    format!(r#""bones": {{ {} }}"#, keys.join(", "))
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[track_caller]
fn near(points: &[[f32; 2]], wanted: &[[f32; 2]]) {
    assert_eq!(points.len(), wanted.len());
    for (a, b) in points.iter().zip(wanted) {
        assert!(distance(*a, *b) < 1e-3, "{points:?} are not {wanted:?}");
    }
}

/// How far a line is turned from straight down, clockwise, in degrees.
fn turned(from: [f32; 2], to: [f32; 2]) -> f32 {
    (from[0] - to[0]).atan2(to[1] - from[1]).to_degrees()
}

#[test]
fn a_skirt_over_hanging_legs_is_as_drawn() {
    let character = Character::parse(CHARACTER).unwrap();
    let drawn = &character.parts()[3].points;
    let wanted: Vec<_> = drawn
        .iter()
        .map(|p| [p[0] as f32 - 50.0, p[1] as f32 - 210.0])
        .collect();
    near(part(&pose(&angles(&[]), 0.0), "skirt"), &wanted);
}

#[test]
fn a_skirt_hangs_down_from_a_body_that_leans() {
    let pose = pose(&angles(&[("torso", 20.0)]), 0.0);
    let skirt = part(&pose, "skirt");
    // The waist turns with the body, the edges do not.
    let waist = (skirt[1][1] - skirt[0][1]).atan2(skirt[1][0] - skirt[0][0]);
    assert!((waist.to_degrees() - 20.0).abs() < 1e-3);
    let drawn = 20f32.atan2(70.0).to_degrees();
    assert!((turned(skirt[0], skirt[2]) - drawn).abs() < 1.5);
    assert!((turned(skirt[1], skirt[3]) + drawn).abs() < 1.5);
}

#[test]
fn the_legs_push_the_edges_up_to_a_limit() {
    for (near, far) in [(-35.0, 25.0), (25.0, -35.0)] {
        let pose = pose(&angles(&[("near", near), ("far", far)]), 0.0);
        let skirt = part(&pose, "skirt");
        // The surface of the leg in front, where the cloth lies on it; then that of the
        // other one. Neither edge goes further in than it is drawn.
        let [in_front, behind] = if near < 0.0 { [4, 5] } else { [5, 4] };
        let surface = |leg: usize, degrees: f32, side: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let [x, y] = pose.joints[leg];
            [x - 50.0 * sin + side * cos, y + 50.0 * cos + side * sin]
        };
        let drawn = 20f32.atan2(70.0).to_degrees();
        let front = turned(skirt[1], surface(in_front, -35.0, 15.0)).min(-drawn);
        assert!((turned(skirt[1], skirt[3]) - front).abs() < 2.5);
        let back = turned(skirt[0], surface(behind, 25.0, -15.0)).max(drawn);
        assert!((turned(skirt[0], skirt[2]) - back).abs() < 2.5);
        let middle = [(skirt[2][0] + skirt[3][0]) / 2.0];
        assert!((skirt[6][0] - middle[0]).abs() < 12.0);
    }
    let front = |angle: f64| {
        let pose = pose(&angles(&[("near", angle)]), 0.0);
        let skirt = part(&pose, "skirt");
        turned(skirt[1], skirt[3])
    };
    assert!((front(-80.0) + 50.0).abs() < 0.1);
    assert!((front(-110.0) + 50.0).abs() < 0.1);
    // A kick straight up, and past it.
    for angle in [-130.0, -150.0, -180.0, -200.0] {
        assert!((front(angle) + 50.0).abs() < 0.1, "{angle}");
    }
}

#[test]
fn an_edge_moves_without_a_jump() {
    let at = |angle: f64| {
        let pose = pose(&angles(&[("near", -angle), ("far", angle / 2.0)]), 0.0);
        part(&pose, "skirt").to_vec()
    };
    let mut before = at(-60.0);
    for step in 1..=480 {
        let now = at(-60.0 + f64::from(step) * 0.25);
        for (a, b) in before.iter().zip(&now) {
            assert!(distance(*a, *b) < 0.6);
        }
        before = now;
    }
}

#[test]
fn the_hem_can_be_turned_further_than_the_waist() {
    let hems = r#""hems": { "skirt": [{ "ms": 0, "turn": [10, -20] }] }"#;
    let (plain, later) = (pose(&angles(&[]), 0.0), pose(hems, 0.0));
    let (plain, later) = (part(&plain, "skirt"), part(&later, "skirt"));
    near(&later[..2], &plain[..2]);
    // An even bend: the line from end to end turns by half of it.
    let by = |from, to| turned(later[from], later[to]) - turned(plain[from], plain[to]);
    assert!((by(0, 2) - 5.0).abs() < 1e-2);
    assert!((by(1, 3) + 10.0).abs() < 1e-2);
    // At half the way down it has turned less.
    assert!((by(1, 5) + 5.0).abs() < 1e-2);
}

#[test]
fn the_edges_of_a_skirt_are_told_in_degrees() {
    let puppet = load(CHARACTER, &angles(&[("near", -90.0)])).unwrap();
    let [back, front] = puppet.skirt_edges(3, 0.0).unwrap();
    assert!((front + 50.0).abs() < 0.1 && back > 10.0);
    assert!(puppet.skirt_edges(1, 0.0).is_none());
}

#[test]
fn a_soft_part_is_as_drawn_when_straight() {
    let pose = pose(&angles(&[("tail_1", -60.0)]), 0.0);
    let wanted: Vec<_> = [5, 50, 90, 125]
        .iter()
        .flat_map(|&y| [[-15.0, y as f32 - 205.0], [-5.0, y as f32 - 205.0]])
        .collect();
    near(part(&pose, "tail"), &wanted);
}

#[test]
fn a_soft_part_bends_evenly_and_stays_as_thick() {
    let bones = [
        ("tail_1", -60.0),
        ("tail_2", 30.0),
        ("tail_3", 30.0),
        ("tail_4", -50.0),
    ];
    let pose = pose(&angles(&bones), 0.0);
    let tail = part(&pose, "tail");
    for row in tail.chunks(2) {
        assert!((distance(row[0], row[1]) - 10.0).abs() < 1e-3);
    }
    // The root and the tip have the angles of the first and of the last bone.
    let across = |row: usize| {
        let [x, y] = [0, 1].map(|n| tail[2 * row + 1][n] - tail[2 * row][n]);
        y.atan2(x).to_degrees()
    };
    assert!(across(0).abs() < 1e-3);
    assert!((across(1) - 30.0).abs() < 1e-3, "the middle of the second");
    assert!((across(3) - 10.0).abs() < 1e-3);

    // The middle line keeps its length: a circle, where every bone bends as much.
    let bones = [
        ("tail_1", -60.0),
        ("tail_2", 30.0),
        ("tail_3", 30.0),
        ("tail_4", 30.0),
    ];
    let pose = self::pose(&angles(&bones), 0.0);
    let tail = part(&pose, "tail");
    let middle = |row: usize| [0, 1].map(|n| (tail[2 * row][n] + tail[2 * row + 1][n]) / 2.0);
    // From 45 to 85 px: 40 degrees of a circle of 30 px for 30 degrees.
    let radius = 30.0 / 30f32.to_radians();
    let chord = 2.0 * radius * 20f32.to_radians().sin();
    assert!((distance(middle(1), middle(2)) - chord).abs() < 1e-3);
}

#[test]
fn a_stretched_part_gets_narrower_and_takes_along_what_hangs_on_it() {
    let pose = pose(r#""stretch": { "torso": [{ "ms": 0, "by": 0.8 }] }"#, 0.0);
    near(
        part(&pose, "torso"),
        &[
            [-25.0, -264.0],
            [25.0, -264.0],
            [-25.0, -200.0],
            [25.0, -200.0],
        ],
    );
    // The head comes down, as big as before.
    near(
        part(&pose, "head"),
        &[[12.5, -264.0], [22.5, -264.0], [12.5, -254.0]],
    );
    // The waist gets wider with the body, the skirt not shorter.
    let skirt = part(&pose, "skirt");
    near(&skirt[..2], &[[-25.0, -200.0], [25.0, -200.0]]);
    assert!((skirt[2][1] + 130.0).abs() < 1.0);
}

#[test]
fn loose_moves_points_and_joints_by_their_share() {
    let pose = pose(
        r#""loose": { "shoulder": [{ "ms": 0, "to": [0, 0] }, { "ms": 1000, "to": [0.2, 0.1] }] }"#,
        500.0,
    );
    near(
        part(&pose, "torso"),
        &[
            [-20.0, -280.0],
            [20.0, -280.0],
            [-10.0, -195.0],
            [10.0, -205.0],
        ],
    );
    near(&part(&pose, "arm")[..1], &[[5.0, -257.5]]);
    near(&part(&pose, "head")[..1], &[[10.0, -280.0]]);
}

#[test]
fn another_part_or_none_takes_the_place() {
    let motion = r#""loop": true,
      "order": [{ "ms": 200, "moves": [{ "part": "torso", "over": "arm" }] }],
      "shown": { "torso": [{ "ms": 100, "part": "front" }, { "ms": 300, "part": "torso" }],
        "tail": [{ "ms": 200, "part": null }] },
      "blur": { "front": [{ "ms": 0, "long": 50 }], "tail": [{ "ms": 0, "long": 50 }] }"#;
    assert_eq!(
        order(&pose(motion, 0.0)),
        ["tail", "torso", "skirt", "head", "arm"]
    );
    assert_eq!(
        order(&pose(motion, 100.0)),
        ["tail", "front", "skirt", "head", "arm"]
    );
    assert_eq!(
        order(&pose(motion, 250.0)),
        ["skirt", "head", "arm", "front"]
    );
    assert_eq!(
        order(&pose(motion, 300.0)),
        ["skirt", "head", "arm", "torso"]
    );
    // Every round starts as the character is.
    assert_eq!(
        order(&pose(motion, 1000.0)),
        ["tail", "torso", "skirt", "head", "arm"]
    );
    // All points are there, drawn or not.
    assert_eq!(pose(motion, 250.0).points.len(), 8 + 4 + 3 + 8 + 3 + 3);

    let puppet = load(CHARACTER, motion).unwrap();
    let blurred = |ms: f64| {
        let mut trail = Trail::default();
        puppet.trail(ms, &mut trail);
        assert_eq!(
            trail.points.len(),
            (trail.parts.iter())
                .map(|&p| puppet.character().parts()[p as usize].points.len() * Trail::STEPS)
                .sum()
        );
        trail.parts
    };
    assert_eq!(blurred(50.0), [0], "what is not drawn leaves no trail");
    assert_eq!(blurred(150.0), [2, 0]);
    assert_eq!(blurred(250.0), [2]);
    assert!(blurred(350.0).is_empty());
    assert_eq!(
        puppet.motion().order_changes().collect::<Vec<_>>(),
        [0.0, 200.0, 100.0, 300.0, 200.0]
    );
}

#[test]
fn a_trail_goes_back_along_the_way() {
    let motion = r#""bones": { "arm": [{ "ms": 0, "angle": 0 }, { "ms": 1000, "angle": 100 }] },
      "root": [{ "ms": 0, "to": [0, 0] }, { "ms": 1000, "to": [9, 0] }],
      "blur": { "arm": [{ "ms": 0, "long": 400 }] }"#;
    let puppet = load(CHARACTER, motion).unwrap();
    let at = |ms: f64| {
        let mut trail = Trail::default();
        puppet.trail(ms, &mut trail);
        trail.points
    };
    let points = at(500.0);
    for step in 1..=Trail::STEPS {
        let earlier = pose(motion, 500.0 - 50.0 * step as f64);
        near(&points[3 * (step - 1)..3 * step], part(&earlier, "arm"));
    }
    // Before its start a motion that plays once has not moved.
    let start = pose(motion, 0.0);
    near(&at(100.0)[21..], part(&start, "arm"));
    near(&at(100.0)[9..12], part(&pose(motion, 50.0), "arm"));
    assert!(at(0.0).is_empty());
    // And at its end it stands still.
    assert!(!at(999.0).is_empty());
    assert!(at(1000.0).is_empty() && at(1000.1).is_empty());
}

#[test]
fn wrong_cloth_names_the_field() {
    for (from, to, message) in [
        (
            r#""legs": ["near", "#,
            r#""legs": ["knee", "#,
            r#"parts[3].skirt.legs[0]: there is no bone "knee""#,
        ),
        (
            r#"["near", "far"]"#,
            r#"["near"]"#,
            "parts[3].skirt.legs: expected two: the back, the front",
        ),
        (
            r#"["near", "far"]"#,
            r#"["near", "near"]"#,
            "parts[3].skirt.legs: expected two different bones",
        ),
        (
            "[[30, 10], [70, 10]]",
            "[[70, 10], [30, 10]]",
            "parts[3].skirt.hem: the back and the front are the other way round at the waist",
        ),
        (
            "[[30, 10], [70, 10]]",
            "[[30, 10], [30, 20]]",
            "parts[3].skirt.waist: the back and the front are at the same x",
        ),
        (
            "[90, 80]]",
            "[90, 10]]",
            "parts[3].skirt.hem: expected both ends further down than those of the waist",
        ),
        (
            r#""along": 50, "#,
            "",
            "parts[3].skirt.along: it is missing",
        ),
        (
            r#""half": 15"#,
            r#""half": 0"#,
            "parts[3].skirt.half: expected more than 0",
        ),
        (
            r#""most": 50"#,
            r#""most": 91"#,
            "parts[3].skirt.most: expected at most 90",
        ),
        (
            r#""most": 50"#,
            r#""most": 50, "length": 3"#,
            "parts[3].skirt.length: there is no such field",
        ),
        (r#""tip": [10, 125],"#, "", "parts[0].tip: it is missing"),
        (
            r#""tip": [10, 125],"#,
            r#""tip": [10, 95],"#,
            "parts[0].tip: it is at the joint before, so the part has no direction",
        ),
        (
            r#""tail_2", "at": [0, 30] }"#,
            r#""tail_2", "at": [0, 30], "loose": { "x": 1 } }"#,
            r#"parts[0].bones[2]: "tail_3" has `loose`, which only the first bone of a part may have"#,
        ),
        (
            r#""tail_3", "tail_4"]"#,
            r#""tail_4"]"#,
            r#"parts[0].bones[2]: "tail_4" does not hang on "tail_2""#,
        ),
        (
            r#""tail_2", "tail_3", "tail_4"]"#,
            r#""tail_9"]"#,
            r#"parts[0].bones[1]: there is no bone "tail_9""#,
        ),
        (
            r#"["head"], "joint""#,
            r#"["head"], "tip": [1, 1], "joint""#,
            "parts[4].tip: only a part with three or more bones has one",
        ),
        (
            "[0, 0, 1, -1]",
            "[0, 0, 1]",
            "parts[1].loose.shoulder: expected 4 numbers, one for each point",
        ),
        (
            "[0, 0, 1, -1]",
            r#"[0, 0, "1", 1]"#,
            "parts[1].loose.shoulder[2]: expected a number",
        ),
        (
            r#""tip": [10, 125],"#,
            r#""tip": [10, 125], "loose": {},"#,
            "parts[0].loose: only a part with one bone and no skirt has it",
        ),
        (
            r#""instead_of": "torso""#,
            r#""instead_of": "back""#,
            r#"parts[2].instead_of: there is no part "back""#,
        ),
        (
            r#""instead_of": "torso""#,
            r#""instead_of": "front""#,
            "parts[2].instead_of: expected another part",
        ),
        (
            r#"["head"], "joint""#,
            r#"["head"], "instead_of": "front", "joint""#,
            r#"parts[4].instead_of: "front" itself stands instead of another part"#,
        ),
        (
            r#"{ "shoulder": 0.5 }"#,
            "3",
            "skeleton.bones[3].loose: expected an object {…}",
        ),
    ] {
        assert_eq!(CHARACTER.matches(from).count(), 1, "{from}");
        let error = load(&CHARACTER.replace(from, to), &angles(&[])).unwrap_err();
        assert_eq!(error, message);
    }
}

#[test]
fn a_motion_that_does_not_fit_names_the_field() {
    for (motion, message) in [
        (
            r#""stretch": { "toe": [{ "ms": 0, "by": 1 }] }"#,
            "motion.stretch.toe: the character has no such bone",
        ),
        (
            r#""stretch": { "torso": [{ "ms": 0, "by": 0 }] }"#,
            "motion.stretch.torso[0].by: expected more than 0",
        ),
        (
            r#""stretch": { "tail_2": [{ "ms": 0, "by": 1 }] }"#,
            "motion.stretch.tail_2: a part on this bone bends, and can not be stretched",
        ),
        (
            r#""loose": { "hair": [{ "ms": 0, "to": [0, 0] }] }"#,
            "motion.loose.hair: nothing of the character goes by it",
        ),
        (
            r#""loose": { "shoulder": [{ "ms": 0, "to": 1 }] }"#,
            "motion.loose.shoulder[0].to: expected a list […]",
        ),
        (
            r#""hems": { "tail": [{ "ms": 0, "turn": [0, 0] }] }"#,
            "motion.hems.tail: this part is no skirt",
        ),
        (
            r#""hems": { "coat": [{ "ms": 0, "turn": [0, 0] }] }"#,
            "motion.hems.coat: the character has no such part",
        ),
        (
            r#""shown": { "coat": [{ "ms": 0, "part": null }] }"#,
            "motion.shown.coat: the character has no such part",
        ),
        (
            r#""shown": { "front": [{ "ms": 0, "part": null }] }"#,
            r#"motion.shown.front: it stands instead of "torso": name that one"#,
        ),
        (
            r#""shown": { "torso": [{ "ms": 0, "part": "back" }] }"#,
            r#"motion.shown.torso[0].part: the character has no part "back""#,
        ),
        (
            r#""shown": { "torso": [{ "ms": 0, "part": "head" }] }"#,
            r#"motion.shown.torso[0].part: "head" does not stand instead of "torso""#,
        ),
        (
            r#""shown": { "torso": [{ "ms": 0 }] }"#,
            "motion.shown.torso[0].part: it is missing",
        ),
        (
            r#""order": [{ "ms": 0, "moves": [{ "part": "front", "over": "head" }] }]"#,
            r#"motion.order[0].moves[0].part: "front" stands instead of "torso": name that one"#,
        ),
        (
            r#""blur": { "coat": [{ "ms": 0, "long": 1 }] }"#,
            "motion.blur.coat: the character has no such part",
        ),
        (
            r#""blur": { "arm": [{ "ms": 0, "long": -1 }] }"#,
            "motion.blur.arm[0].long: expected 0 or more",
        ),
    ] {
        assert_eq!(load(CHARACTER, motion).unwrap_err(), message);
    }
}
