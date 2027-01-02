# The motion tool

`piying-tool` turns a few numbers into a run or a walk whose feet do not slide, and poses written by hand into a motion that plays once (a start, a stop, a brake, a turn), for any side-view character with two arms and two legs. It also cuts the pieces out of their background, checks a motion, works out its shadow, and writes it in the form that a Quick Brown Fox ticket can play.

It reads and writes the files of [format.md](format.md). The character faces right.

## Running it from another repo

Needs Rust 1.88 or newer (`cargo`), but no login and no administrator rights. Everything goes into the folder `.piying`; put that in `.gitignore`.

```bash
cargo install --quiet --locked --git https://github.com/xyzith/piying --rev REV --root .piying piying-tool && .piying/bin/piying-tool move character.json run.numbers.json -o run.json
```

`REV` is the full hash of the commit to use. `git ls-remote https://github.com/xyzith/piying main` prints the newest one; write it down in your repo, so that everybody gets the same version. The first time takes a minute or so; after that the line finds the tool in place and runs it at once. The commands below leave the first half out.

In this repo: `cargo run --quiet -p piying-tool -- move …`

## From pieces to a motion to choose

1. Draw the pieces, each on one plain colour ([Pieces](#pieces)).
2. `cut` each of them; for arms, legs and feet with `--far`, which also writes the darker copy for the far side.
3. Measure the joints on the pictures `cut` wrote, and write `character.json` ([The character](#the-character)).
4. Copy the numbers of a run or a walk ([web/demo/run.numbers.json](../web/demo/run.numbers.json), [web/demo/walk.numbers.json](../web/demo/walk.numbers.json)), and change what you want ([Numbers](#numbers)). Their `soft`, `hem` and `blur` name parts of the dummy: write your character's own there, or leave them out. One file of numbers for each candidate.
5. `move` for each candidate. If the leg is too short, take a smaller `step` or a smaller `height`.
6. Show the candidates. Where the program that shows them plays the files of `piying` itself, give it those: `character.json`, its pictures and the motion, as they are. Everywhere else `ticket` for each candidate, and show the JSON it writes on the ticket (`--image run-a/run.json`); motion blur is missing there.
7. For the motion that was chosen: `shadow`, if the program that plays it draws one.

## Commands

Options may stand anywhere. Without `-o`, `move`, `pose` and `shadow` print what they make. An error goes to stderr, the command ends with 1, and nothing is written. A file that a command reads is never written over.

### `move CHARACTER.json NUMBERS.json [-o MOTION.json]`

Makes the motion, a loop of one round. It starts as the near foot lands; the far foot does the same half a round later. First come the places of the feet, then the angles of the legs that reach them, so the character's own proportions count: make the motion of each character with its own file, from the same numbers. Only the angles are written.

Where a leg cannot reach, the message says which foot, when, and by how much; then every foot is checked as by `check`.

```
near foot at 0 ms: the leg is 23.4 px too short to reach the ground
```

### `pose CHARACTER.json POSES.json [-o MOTION.json]`

Makes a motion that plays once from poses written by hand: [Poses](#poses). You write where the hip and the feet are; the angles of the legs are worked out from them. Where a leg cannot reach, or a foot does not slide as far as written, it fails like `move` and `check`:

```
far foot at 120 ms: the leg is 23.4 px too short to reach its place
near foot from 80 to 160 ms: slides 31.2 px on the ground, but 24 px are written
```

### `check CHARACTER.json MOTION.json [--poses POSES.json]`

Prints a line of JSON for each time it looked at, about every 8 ms:

```
{"ms":0,"near":{"height":0,"x":61.2,"ground":true},"far":{"height":38.5,"x":-120.4,"ground":false}}
```

`height` is that of the lowest point of the sole above the ground, `x` where that point is along the ground, both in px, with the way the character has gone. `ground` says whether the foot stands on it: up to 0.5% of the leg's length off.

For a motion that plays once, `--poses` names the poses it was made from: then each foot has to slide as far as they say, no more and no less, and may stay in the air. Without it, no sliding at all is allowed.

It fails when a foot slides by more than 2% of the leg's length (about 1% of the body's height) while it stands, goes more than 0.5% below the ground, or, in a loop, never comes down to it:

```
far foot at 408 ms: slides 9.1 px on the ground (4.0 px is allowed)
near foot at 120 ms: 6.2 px below the ground
near foot at 96 ms: does not reach the ground, 12 px are missing
```

### `shadow CHARACTER.json MOTION.json [-o SHADOW.json]`

The numbers for a shadow on the ground, at the same times as `check`. It makes no picture.

```json
{ "ms": 640, "shadow": [{ "ms": 0, "x": 20.5, "width": 110.2, "airborne": false }] }
```

`x` is the middle, in px like the points of the parts: add the character's `root`. `width` is in px too: a foot widens the shadow the more the closer it is to the ground. `airborne`: both feet are off the ground. For the moments between two samples, go evenly from one to the other, and in a loop from the last to the first of the next round.

### `cut PICTURE -o PIECE.png [--far FAR.png] [--shade 0.68] [--scale 1]`

Makes the plain background of a PNG, JPEG or WebP transparent. The background's colour is that of most of the border. Make it even, and of a colour that the piece has nothing close to: what differs from it only a little may go too, and parts of a gradient may stay. Pixels on the edge, which are part background and part piece, get the piece's own colour and are as transparent as they have to be. That colour is looked for from the edge inwards, so lines and areas in another colour are best 4 px or more away from an edge without an outline. Outlines are best darker than both the background and what they go around, and 2 px or wider; one whose colour lies between those two looks like a blurred edge, and needs 4 px. A strong blue is darker than it looks, so that even a dark outline is hardly darker than it and may get holes: take green or magenta. On white or grey, soft shading along an edge without an outline may become see-through too. Use PNG where you can: JPEG and lossy WebP blur the colours of an edge, most on a strong background like green, and the more the lower the quality. Gaps narrower than about 3 px, such as between two fingers, come clean only in a PNG, on a strong colour; so do pointed tips without an outline, such as of hair. Areas of the background's colour inside the piece go too, unless they are tiny.

`--far` also writes the same shape in darker colours, `--shade` times as bright. `--scale` makes both smaller or bigger. The picture is not trimmed: without `--scale`, each pixel stays where it was. One whose background is transparent already is an error.

### `ticket CHARACTER.json MOTION.json -o FOLDER/NAME.json [--across WIDTH]`

Writes the motion for a Quick Brown Fox ticket: one JSON file, and the pictures next to it, one for each part, named after it, of the same kind as before (`<part>.png`, `<part>.webp`). They are read from the character's folder. Use a folder of its own for each candidate; one where a picture of the character would be written over is an error.

What a ticket can play has no motion blur, so the file has none: everything in it is sharp. Where a program plays the files of `piying` itself, give it those and not this one. Skirts, soft parts, local movement and changed pictures are all in it. A motion that plays once is played over and over by the ticket's page.

It runs on the spot. With `--across` it runs through a picture so many px wide, from outside on the left to outside on the right.

A key every 16 ms holds the places of all points, as the skeleton gives them; longer motions have them further apart, so that there are at most 500. What is beyond the page's limits (3 MB for the JSON and the pictures together, 5000 points for each picture, 4096 px for each side, 64 parts) is an error. If the pictures are too big, save them as WebP or make them smaller with `cut --scale`.

It prints `{"width":…,"height":…,"origin":[x,y],"frames":…}`; `origin` is where the character's origin is in the first frame. On the spot it stays there; with `--across` it moves on with `travel`.

## Numbers

```json
{
  "ms": 640,
  "step": 1.1,
  "ground": 0.36,
  "ahead": -0.1,
  "height": 0.94,
  "bounce": 0.05,
  "lean": 12,
  "sway": 2,
  "foot": { "land": 8, "leave": 40 },
  "knee": { "lift": 50, "bend": 100 },
  "arm": { "swing": 42 },
  "elbow": { "bend": 85, "swing": 15 },
  "follow": { "hair": { "late": 60, "swing": 8 } },

  "stretch": 0.006,
  "shoulder": { "swing": 0.03 },
  "loose": { "hair_ends": { "at": [-0.01, 0.01], "swing": [0.01, 0.03], "late": 60 } },
  "soft": { "tail": { "hang": [0, 0], "swing": [9, 24], "late": [0, 150] } },
  "hem": { "skirt": { "late": 32 } },
  "blur": { "long": 30, "parts": ["arm_near", "arm_far", "leg_near", "leg_far", "shoe_near", "shoe_far", "tail"] }
}
```

Lengths are in lengths of the character's own leg, from the hip to the sole when it is straight; angles are in degrees. `follow` and everything below it may be left out, and is not in the motion then.

| Field | |
|---|---|
| `ms` | How long one round takes: two steps. |
| `step` | How far it is from where one foot lands to where the other one does. |
| `ground` | The share of the round that each foot is on the ground. Less than 0.5 is a run: twice in a round both feet are off the ground. More is a walk: twice both are on it. |
| `ahead` | How far the middle of the time on the ground lies in front of the hip; behind it when negative. |
| `height` | How high the hip is, on average. 1 would be a straight leg. |
| `bounce` | How much higher the hip is at its highest than at its lowest. In a run it is lowest when the foot on the ground is under the body, in a walk it is highest there. |
| `lean` | How far the torso leans forward. The head stays level. |
| `sway` | How much the lean changes with every step, to each side of `lean`. |
| `foot.land` | How far the toes point up when the foot lands on its heel. 0: it lands flat. |
| `foot.leave` | How far the heel is up when the foot leaves the ground over its tip. |
| `knee.lift` | How far the thigh is raised to the front at its highest, from hanging straight down. |
| `knee.bend` | How far the knee bends when the leg swings through. |
| `arm.swing` | How far the arm swings to each side, against the leg on its side. |
| `elbow.bend`, `elbow.swing` | How far the elbow is bent, and how much more and less as the arm swings. |
| `follow` | Bones that follow the body, such as hair: the bone's name → `swing`, how far it swings to each side of its angle at rest, and `late`, how many ms it is behind the body's going up and down. Hair in several pieces, each on a bone of its own: give those further out a bigger `late`. A bone the character does not have is an error. |
| `stretch` | How much longer the torso is when the body is highest, and shorter when it is lowest, as a share of its length. 0.006 in a run, 0.003 in a walk. |
| `shoulder.swing` | How far the near shoulder goes forward with its arm, and back. It moves what the character has as `loose` under the name `shoulder`; give the far shoulder −1 there, and it goes the other way. |
| `loose` | Names of `loose` of the character (hair ends, a hood, the back hem of a coat) → `at`, where they are on average, `swing`, how far they go to the other side of it as the body rises, and `late`, how many ms they are behind the body. Pairs are x, y. |
| `soft` | Soft parts (a tail, long hair), by the part's name. Each field is a pair, for the root and for the tip, with what lies between in proportion. `hang`: the angle on average, on top of the one at rest; `swing`: how far it goes to each side of it, as `follow`; `late`: how many ms it is behind the body. Give the tip more swing than the root. The body goes up and down twice in a round, so a tip that is late by a bit less than a quarter of the round still goes the old way when the root has turned back: the S. |
| `hem` | Skirts, by the part's name → `late`, how many ms the hem is behind the waist. |
| `blur` | `long`: how many ms of movement the named `parts` are smeared over. Legs and feet are sharp while their foot is on the ground. 0.6 of the time between two pictures of a drawn animation looks right, 30 ms in a run. |

## Poses

What `pose` reads: the times that matter, and at each the numbers you decide. Between them it goes on smoothly.

```json
{
  "motions": { "stand": "stand.json", "run": "run.json" },
  "soft": { "tail": { "late": 150, "more": 1.3 } },
  "blur": { "long": 30, "parts": ["leg_near", "leg_far", "tail"] },
  "poses": [
    { "ms": 0, "mix": [{ "motion": "run", "ms": 320 }], "x": 0 },
    { "ms": 80, "x": 0.45, "height": 0.84, "lean": -8, "head": 2,
      "arm": { "near": -30, "far": 25 }, "elbow": { "near": 50, "far": 60 },
      "stretch": 0.96, "soft": { "tail": [20, 30, 34] },
      "foot": { "near": { "x": 0.8, "angle": -12 }, "far": { "x": 0.1, "lift": 0.12, "angle": 40 } } },
    { "ms": 200, "x": 0.7, "height": 0.86, "lean": -4,
      "foot": { "near": { "slide": 0.15, "angle": 0 }, "far": { "x": 0.45, "angle": 0 } } },
    { "ms": 400, "mix": [{ "motion": "stand", "ms": 0 }], "x": 0.75 }
  ]
}
```

Lengths are in lengths of the leg, angles in degrees, as in [Numbers](#numbers).

| Field | |
|---|---|
| `motions` | Only for `mix`: a name for each motion, a finished file for the same character, its path seen from the file of the poses. |
| `soft` | Soft parts that go on by themselves, by the part's name: the tip does what the root does `late` ms later and `more` times as far, what lies between in proportion. This comes on top of the poses; it starts from nothing at 0 ms, and is over once the root has been still for `late` ms. When the last pose is just one `mix`, it fades out over the last `late` ms, so that the part ends as the motion it leads to has it. |
| `blur` | As in [Numbers](#numbers). |
| `poses` | At least two. The first is at 0 ms, the last at the end of the motion. |

Each pose has its `ms`. Everything else may be left out:

| Field of a pose | |
|---|---|
| `mix` | The pose to start from: a list of `motion`, `ms` (the moment in it) and `share`; the shares add up to 1, left out it is 1. Whatever the pose does not write itself comes from here, the places of the feet too. `tip`: the share for the tips of soft parts, when it is another one. Without `mix`, what is not written is as at rest, and both feet have to be written. |
| `x` | How far the character has gone since 0 ms. Left out: as far as in the pose before. |
| `height` | How high the hip is. |
| `lean` | How far the torso leans forward. |
| `head` | The head's angle on the screen, 0 is level. |
| `arm`, `elbow` | `near` and `far`: the arm's angle against the torso, positive is back; how far the elbow is bent. |
| `foot` | `near` and `far`, below. |
| `bones` | Other bones by name: the angle on top of the one at rest. |
| `soft` | Soft parts by name: a list of angles from the root to the tip, at even distances, on top of those at rest. |
| `stretch` | How long the torso is, 1 as drawn: 0.96 squashed, 1.05 stretched. |
| `loose` | Names of `loose` → [x, y]. |
| `hem` | Skirts by name: how many degrees the hem is turned more than the waist, at both edges. |
| `shown` | Parts by name → the part that is drawn in its place from here on, or `null` for none. It changes at once, and stays until another pose changes it. A pose with `mix` starts again from what the motion with the biggest share shows, and takes the order of the parts from it too. |

A foot:

| Field | |
|---|---|
| `x` | Where its ankle is along the ground when the foot stands flat there, counted from where the character's origin is at 0 ms. A foot that stands keeps its `x`, also while it rolls over its tip or comes down from its heel. |
| `angle` | How far the heel is up, seen from a flat foot; negative: the toes are up. Left out: 0. |
| `lift` | How high the lowest point of the foot is above the ground. Left out: 0, it stands. |
| `slide` | How far it slides along the ground since the pose before, forwards; negative: backwards. Then `x` can be left out. A foot that stands in both poses and has another `x` without the same `slide` is an error. |

Left out, the foot is where `mix` has it, seen from the character.

To join another motion without a jump, give the first or the last pose just one `mix` with the moment of that motion it follows or leads to, and no other numbers but `x`. Play that motion from that moment on, and add how far the character has gone: the last `x`, or `root` of the pose at the end, less `root` of the other motion at its moment.

Ways that work:

- A start: 0 ms the stand alone, then one or two mixes of the stand and one moment of the walk with both feet on or near the ground, the feet and the height written by hand, at the end that moment alone. Do not let the hip drop at once. A foot that left the ground goes forward at once. A stop is the same the other way round.
- A brake: the front foot braces and slides a little, the body leans back and the hip sinks; the distance gets shorter from pose to pose, the time longer. Squash and stretch the torso only a little. Leave some 500 ms after the body stands for the tail to come to rest.
- A turn: 5 poses 60 to 80 ms apart, `shown` with the body and the head drawn from half the side and from the front between them, `null` for the limbs these pictures have already. Smear hair and tail only. The pictures for the other direction are parts like any other.

## The character

The format leaves the names of the bones open; the tool needs these. Each side has its own: `_near` is the one towards the viewer, `_far` the other.

| Bone | Its joint |
|---|---|
| `torso` | the hip or the waist, around which the body leans |
| `arm_near`, `forearm_near` | the shoulder; the elbow. The forearm hangs on the arm. |
| `thigh_near`, `shin_near`, `foot_near` | the hip; the knee; the ankle. Each hangs on the one before. |
| `heel_near`, `ball_near`, `tip_near` | No joints, but the sole: the back end, the ball and the tip of the foot, where the shoe or the bare skin touches the ground. All three hang on the foot. |
| `tail_1`, `tail_2` … | Only with a soft part, and under any names: its chain. The first one hangs on the bone that carries it, for a tail the `pelvis`. Three to five are enough. |

The thighs hang on a bone that does not lean, such as a `pelvis`, not on the torso. `head` is optional; it stays level. Any other bones, such as `neck`, `hand_near` or hair, go along with what they hang on, unless they are named in `follow`.

The foot rolls over the three points of the sole, so measure them on the outline of the drawn foot: where they are is where it touches the ground.

## Pieces

- A side view facing right. All pieces in the same size, at the same angle, each alone in its picture, on one plain colour that is found nowhere in the piece. An outline is best darker than both the background and the piece (`cut` above says how wide).
- Limbs hang straight down, the foot points to the right with its sole level, hair hangs as at rest.
- One arm and one leg are enough; the far ones are the darker copies.
- A limb of ball joints is a piece for each segment (upper arm, forearm, hand, thigh, shin, foot), each on one bone. Let the pieces overlap at the joint, around the ball: then no gap opens when it bends. A limb without visible joints is one whole piece on two bones, with `bend`.
- One px of a picture is one px of the skeleton. When the drawings are bigger than needed, or not all the same size, bring them to one size with `cut --scale`. Twice the size it is shown at is enough.

Measuring: for each piece, the px on its picture where it turns; that is the part's `joint`. For a bone's `at`, take the place of its joint minus that of its parent's joint, on the parent's picture: for the shin, the knee minus the hip on the picture of the thigh. A `skirt`'s fields, the `tip` of a soft part and the weights of `loose` are measured on their own pictures too ([format.md](format.md)). `heel`, `ball` and `tip` are measured the same way on the picture of the foot, from the ankle.

For a piece on one bone, the mesh is the picture's rectangle: a piece of 80 × 200 px has `"points": [0, 0, 80, 0, 0, 200, 80, 200], "triangles": [0, 1, 2, 1, 3, 2]`.

`unit` is the length of the leg, and the first bone (`pelvis`) is as high above the ground as it is when standing. The order of the parts from back to front: far arm, far leg, near leg, torso, neck, head, near arm; hair behind the head comes before the torso, a tail before the far leg, and a skirt after the torso, before the head. In one limb, put the upper segment in front of the lower one or behind it, as the joint was drawn.

## What it cannot do

- Characters with other than two legs, seen from the front, or running uphill; feet that stand on something, sitting and lying.
- Sway cloth in the wind: a skirt follows the legs and its hem comes later, no more.
- Work out a brake or a turn by itself. It reaches the places that you write, and smooths between them.
- Draw the pictures between two views of a turn, or turn a picture over.
- Motion blur in what `ticket` writes.
