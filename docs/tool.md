# The motion tool

`piying-tool` turns a few numbers into a run or a walk whose feet do not slide, for any side-view character with two arms and two legs. It also cuts the pieces out of their background, checks a motion, works out its shadow, and writes it in the form that a Quick Brown Fox ticket can play.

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
4. Copy the numbers of a run or a walk ([web/demo/run.numbers.json](../web/demo/run.numbers.json), [web/demo/walk.numbers.json](../web/demo/walk.numbers.json)), and change what you want ([Numbers](#numbers)). One file of numbers for each candidate.
5. `move` for each candidate. If the leg is too short, take a smaller `step` or a smaller `height`.
6. `ticket` for each candidate, and show the JSON it writes on the ticket (`--image run-a/run.json`).
7. For the motion that was chosen: `shadow`, if the program that plays it draws one.

## Commands

Options may stand anywhere. Without `-o`, `move` and `shadow` print what they make. An error goes to stderr, the command ends with 1, and nothing is written. A file that a command reads is never written over.

### `move CHARACTER.json NUMBERS.json [-o MOTION.json]`

Makes the motion, a loop of one round. It starts as the near foot lands; the far foot does the same half a round later. First come the places of the feet, then the angles of the legs that reach them, so the character's own proportions count: make the motion of each character with its own file, from the same numbers. Only the angles are written.

Where a leg cannot reach, the message says which foot, when, and by how much; then every foot is checked as by `check`.

```
near foot at 0 ms: the leg is 23.4 px too short to reach the ground
```

### `check CHARACTER.json MOTION.json`

Prints a line of JSON for each time it looked at, about every 8 ms:

```
{"ms":0,"near":{"height":0,"x":61.2,"ground":true},"far":{"height":38.5,"x":-120.4,"ground":false}}
```

`height` is that of the lowest point of the sole above the ground, `x` where that point is along the ground, both in px, with the way the character has gone. `ground` says whether the foot stands on it: up to 0.5% of the leg's length off.

It fails when a foot slides by more than 2% of the leg's length (about 1% of the body's height) while it stands, goes more than 0.5% below the ground, or never comes down to it:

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

`x` is the middle, in px like the points of the parts: add the character's `root`. `width` is in px too: a foot widens the shadow the more the closer it is to the ground. `airborne`: both feet are off the ground. For the moments between two samples, go evenly from one to the other, and from the last to the first of the next round.

### `cut PICTURE -o PIECE.png [--far FAR.png] [--shade 0.68] [--scale 1]`

Makes the plain background of a PNG, JPEG or WebP transparent. The background's colour is that of most of the border. Make it even, and of a colour that the piece has nothing close to: what differs from it only a little may go too, and parts of a gradient may stay. Pixels on the edge, which are part background and part piece, get the piece's own colour and are as transparent as they have to be. That colour is looked for from the edge inwards, so lines and areas in another colour are best 4 px or more away from an edge without an outline. Outlines are best darker than both the background and what they go around, and 2 px or wider; one whose colour lies between those two looks like a blurred edge, and needs 4 px. A strong blue is darker than it looks, so that even a dark outline is hardly darker than it and may get holes: take green or magenta. On white or grey, soft shading along an edge without an outline may become see-through too. Use PNG where you can: JPEG and lossy WebP blur the colours of an edge, most on a strong background like green, and the more the lower the quality. Gaps narrower than about 3 px, such as between two fingers, come clean only in a PNG, on a strong colour; so do pointed tips without an outline, such as of hair. Areas of the background's colour inside the piece go too, unless they are tiny.

`--far` also writes the same shape in darker colours, `--shade` times as bright. `--scale` makes both smaller or bigger. The picture is not trimmed: without `--scale`, each pixel stays where it was. One whose background is transparent already is an error.

### `ticket CHARACTER.json MOTION.json -o FOLDER/NAME.json [--across WIDTH]`

Writes the motion for a Quick Brown Fox ticket: one JSON file, and the pictures next to it, one for each part, named after it, of the same kind as before (`<part>.png`, `<part>.webp`). They are read from the character's folder. Use a folder of its own for each candidate; one where a picture of the character would be written over is an error.

It runs on the spot. With `--across` it runs through a picture so many px wide, from outside on the left to outside on the right.

A key every 16 ms holds the places of all points, as the skeleton gives them; longer motions have them further apart, so that there are at most 500. What is beyond the page's limits (3 MB for the JSON and the pictures together, 5000 points for each picture, 4096 px for each side, 64 parts) is an error. If the pictures are too big, save them as WebP or make them smaller with `cut --scale`.

It prints `{"width":…,"height":…,"origin":[x,y],"frames":…}`; `origin` is where the character's origin is in the first frame. On the spot it stays there; with `--across` it moves on with `travel`.

## Numbers

```json
{
  "ms": 640,
  "step": 1.1,
  "ground": 0.36,
  "ahead": -0.02,
  "height": 0.9,
  "bounce": 0.05,
  "lean": 12,
  "sway": 2,
  "foot": { "land": 8, "leave": 50 },
  "knee": { "lift": 50, "bend": 100 },
  "arm": { "swing": 42 },
  "elbow": { "bend": 85, "swing": 15 },
  "follow": { "hair": { "late": 60, "swing": 8 } }
}
```

Lengths are in lengths of the character's own leg, from the hip to the sole when it is straight; angles are in degrees. All but `follow` are needed.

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

## The character

The format leaves the names of the bones open; the tool needs these. Each side has its own: `_near` is the one towards the viewer, `_far` the other.

| Bone | Its joint |
|---|---|
| `torso` | the hip or the waist, around which the body leans |
| `arm_near`, `forearm_near` | the shoulder; the elbow. The forearm hangs on the arm. |
| `thigh_near`, `shin_near`, `foot_near` | the hip; the knee; the ankle. Each hangs on the one before. |
| `heel_near`, `ball_near`, `tip_near` | No joints, but the sole: the back end, the ball and the tip of the foot, where the shoe or the bare skin touches the ground. All three hang on the foot. |

The thighs hang on a bone that does not lean, such as a `pelvis`, not on the torso. `head` is optional; it stays level. Any other bones, such as `neck`, `hand_near` or hair, go along with what they hang on, unless they are named in `follow`.

The foot rolls over the three points of the sole, so measure them on the outline of the drawn foot: where they are is where it touches the ground.

## Pieces

- A side view facing right. All pieces in the same size, at the same angle, each alone in its picture, on one plain colour that is found nowhere in the piece. An outline is best darker than both the background and the piece (`cut` above says how wide).
- Limbs hang straight down, the foot points to the right with its sole level, hair hangs as at rest.
- One arm and one leg are enough; the far ones are the darker copies.
- A limb of ball joints is a piece for each segment (upper arm, forearm, hand, thigh, shin, foot), each on one bone. Let the pieces overlap at the joint, around the ball: then no gap opens when it bends. A limb without visible joints is one whole piece on two bones, with `bend`.
- One px of a picture is one px of the skeleton. When the drawings are bigger than needed, or not all the same size, bring them to one size with `cut --scale`. Twice the size it is shown at is enough.

Measuring: for each piece, the px on its picture where it turns; that is the part's `joint`. For a bone's `at`, take the place of its joint minus that of its parent's joint, on the parent's picture: for the shin, the knee minus the hip on the picture of the thigh. `heel`, `ball` and `tip` are measured the same way on the picture of the foot, from the ankle.

For a piece on one bone, the mesh is the picture's rectangle: a piece of 80 × 200 px has `"points": [0, 0, 80, 0, 0, 200, 80, 200], "triangles": [0, 1, 2, 1, 3, 2]`.

`unit` is the length of the leg, and the first bone (`pelvis`) is as high above the ground as it is when standing. The order of the parts from back to front: far arm, far leg, near leg, torso, neck, head, near arm; hair behind the head comes before the torso. In one limb, put the upper segment in front of the lower one or behind it, as the joint was drawn.
