# The format

Numbers and pictures only: no formula, no code. There are two things, the **character** (`skeleton`, `pictures`, `parts`) and the **motion** (`motion`). They are written apart, so that one motion serves every character whose bones have the same names. Each is a JSON file of its own, or both are in one file; whoever reads the one skips the other's fields. Any other field is an error, and so is the same field twice.

A character:

```json
{
  "skeleton": {
    "unit": 200,
    "bones": [
      { "name": "pelvis", "at": [0, -200] },
      { "name": "thigh", "parent": "pelvis", "at": [0, 0] },
      { "name": "shin", "parent": "thigh", "at": [0, 90], "angle": 5 }
    ]
  },
  "pictures": { "leg": "leg.png", "body": "body.png" },
  "parts": [
    { "name": "leg", "picture": "leg", "bones": ["thigh", "shin"], "bend": 40, "joint": [20, 20],
      "points": [0, 0, 40, 0, 0, 110, 40, 110, 0, 220, 40, 220], "triangles": [0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4] },
    { "name": "body", "picture": "body", "bones": ["pelvis"], "joint": [30, 120],
      "points": [0, 0, 60, 0, 0, 130, 60, 130], "triangles": [0, 1, 2, 1, 3, 2] }
  ]
}
```

A motion:

```json
{
  "motion": {
    "ms": 1000,
    "loop": true,
    "travel": [1.5, 0],
    "root": [{ "ms": 0, "to": [0, 0] }, { "ms": 500, "to": [0.75, -0.02] }],
    "bones": {
      "thigh": [{ "ms": 0, "angle": -20 }, { "ms": 500, "angle": 20 }],
      "shin": [{ "ms": 0, "angle": 0, "hold": true }, { "ms": 700, "angle": 50 }]
    },
    "order": [{ "ms": 250, "moves": [{ "part": "leg", "over": "body" }] }, { "ms": 750, "moves": [] }]
  }
}
```

## Places and angles

- Lengths are px, x to the right, y **down**. Pairs of numbers are x, y. The character's origin is the point that `root` moves; put it on the ground under the character, and the ground is y = 0.
- Angles are degrees, **clockwise** as seen on the screen. For a limb that hangs down on a character facing right, a positive angle swings it back, a negative one forward.
- Every bone has a space of its own: its joint is (0, 0), and it turns with the bone and with all bones above it. A part is drawn as it looks when its bone has not turned at all (all angles 0), a limb for example hanging straight down, whatever the angle at rest is.
- Limits: numbers from -1000000 to 1000000. A file nests at most 64 deep.

## Character

`skeleton`

| Field | |
|---|---|
| `unit` | How many px one unit of the motion's `root` and `travel` is, more than 0. Take the same measure on every character, such as the length of the leg: then a bigger one also takes bigger steps. |
| `bones` | At least one. A bone stands after the one it hangs on. |
| `bones[].name` | Its name; a motion names it so. No two the same. |
| `bones[].parent` | The bone it hangs on. Left out: the character's origin. |
| `bones[].at` | Where its joint is, in the space of the parent. |
| `bones[].angle` | Its angle at rest, against the parent. Left out: 0. |
| `bones[].loose` | Names of `loose` in the motion → how much of it the bone's joint goes along with, in the parent's space. For an arm whose shoulder moves ([Local movement](#local-movement)). In a part with several bones, only the first may have it. |

`pictures`: a name for each picture → its file, a plain file name without a folder. Where the files are is up to the program that loads the character.

`parts`, from **back to front**, at least one:

| Field | |
|---|---|
| `name` | Its name; `order` in a motion names it so. No two the same. |
| `picture` | A name in `pictures`. Several parts may use one picture. |
| `bones` | One bone: the part is fixed to it. Two, the second hanging on the first: the part is one whole limb and bends where the second has its joint (knee, elbow). Three or more, each hanging on the one before: a [soft part](#soft-parts). |
| `joint` | Where the joint of the first bone is on the picture. |
| `bend` | Only with two bones, and needed there: the length of the stretch in which the limb bends, half of it on each side of the second joint. At least as long as the limb is thick, or the inner side folds at a right angle. |
| `tip` | Only with three or more bones, and needed there: where the soft part ends on the picture, [x, y]. |
| `skirt` | Only with one bone: the part is cloth around the legs ([Skirts](#skirts)). |
| `loose` | Only with one bone and without `skirt`: names of `loose` in the motion → how much of it each point goes along with, one number for each point ([Local movement](#local-movement)). |
| `instead_of` | The name of another part that this one can stand in for. It is not drawn until the motion's `shown` says so, and then in the other part's place in the order ([Other pictures](#other-pictures)). |
| `points` | The mesh: x, y of each point on the picture, in its px. 3 to 65535 points. |
| `triangles` | Three point numbers each, counted from 0. What no triangle covers is not drawn. |

A picture has the size of the character: one px of it is one px of the skeleton. On a picture of a limb, the second joint is at `joint` plus the second bone's `at`. Give a limb rows of points across it, close together (a few px) where it bends.

In the bend the middle line of the limb is an arc that runs smoothly into both halves, and the limb keeps its thickness. Angles between two bones beyond 180 degrees turn the other way round.

### Soft parts

A tail or long hair is one picture on a chain of three or more bones. On the picture, its middle line goes from `joint` along the bones' `at` to `tip`. The whole line bends evenly: the middle of each bone's stretch has just that bone's angle, and between two middles the angle goes over from one to the other, so there is no corner at a joint. Every point keeps its distance from the middle line, so the part is as thick everywhere as it is drawn. Lay it out nearly straight, with rows of points across it every few px.

What makes it soft is the motion: each bone does what the one before it does, a little later and further. The [motion tool](tool.md) writes such angles from a few numbers.

### Skirts

```json
{ "name": "skirt", "picture": "skirt", "bones": ["torso"], "joint": [70, 10],
  "skirt": { "legs": ["thigh_near", "thigh_far"], "waist": [[40, 10], [100, 10]], "hem": [[12, 90], [128, 90]],
    "along": 47, "half": 24, "most": 46 }, … }
```

| Field | |
|---|---|
| `legs` | The two thighs. |
| `waist` | Where the waist line ends on the picture: the back, then the front, each [x, y]. |
| `hem` | Where the hem ends: the back, then the front. |
| `along` | How far down the thigh, in px from the hip, the cloth lies on it: about as far as the skirt goes. |
| `half` | How far the surface of the thigh is from its middle there, in px, and a little more, so that the leg stays covered. |
| `most` | How far, in degrees from hanging straight down, the legs can push an edge. At more the cloth does not follow any more; otherwise a raised knee pulls it to a point. |

The waist goes with the part's bone. From it the cloth hangs straight down, however the body leans. The front edge is pushed by the thigh that is further in front, the back edge by the other one; neither goes further in than it is drawn when the legs hang. What lies between is spread evenly. The front is where the second point of `waist` is.

The hem can be a little later than the waist: see `hems` in the motion. Give the mesh rows of points from the waist to the hem, and several columns across.

### Local movement

`loose` moves places within one picture, such as the ends of the hair on a picture of a head. The motion has a pair of numbers for each name, x and y; each point goes along with it as much as its own number says: 1 is all of it, 0 none, −1 the other way. Give every point of the face 0, and the face stays exactly as on the picture. Numbers that go from 0 to 1 over several rows of points keep the change soft. With several names on one point, their movements add up.

The movement is in the space of the part's bone, so it turns with it. A bone with `loose` has its joint moved in the same way, and everything that hangs on it: the near shoulder is 1 on the points of the body around it and on the bone of the near arm, the far one −1.

### Other pictures

A body seen from the front is a part of its own with `"instead_of": "torso"`, with its own picture, mesh and joint, and with bones of its own if it needs them. Parts that stand in for another one may stand anywhere in `parts`; `order` in a motion names the part they stand in for, never them.

## Motion

| Field | |
|---|---|
| `ms` | How long it takes (one round, if it loops), more than 0. |
| `loop` | `true`: over and over. Left out or `false`: once, and it stays at its end. |
| `travel` | Only with `loop`: how far each round starts from the one before, in `unit`s. Left out: it stays on the spot. |
| `root` | Keys for where the whole character is, `to` in `unit`s. Left out: [0, 0]. |
| `bones` | Bone name → keys for its `angle`, in degrees **on top of its angle at rest**. A bone that is not named stays at rest. |
| `order` | Times at which parts change places. Left out: always as in `parts`. |
| `stretch` | Bone name → keys `by`, more than 0: how long the parts on this bone are, 1 as drawn. They get as much narrower as they get longer, around the bone's joint. What hangs on the bone moves along but is not stretched itself: a squashed torso leaves the head as it is. Only parts on that one bone; of a skirt, the waist line gets wider and narrower. |
| `loose` | Name → keys `to`, [x, y] in `unit`s: see [Local movement](#local-movement). |
| `hems` | Name of a skirt → keys `turn`, [back, front]: degrees that the hem is turned more than the waist, at either edge. This is how the hem comes later. |
| `shown` | Name of a part → a list of `{ "ms", "part" }`: from `ms` on, `part` is drawn in its place, itself or one that stands `instead_of` it, or nothing when `part` is `null`. Before the first entry, in every round, it is the part itself. |
| `blur` | Name of a part → keys `long`, 0 or more: how many ms of its movement, up to this moment, are seen at once. See [Motion blur](#motion-blur). |

Keys are a list, at least one, each later than the one before:

- `ms`: when, from 0. At most the motion's `ms`; less than it in a loop, where that moment is already the start of the next round.
- Between two keys the value moves evenly from one to the other. With `"hold": true` a key keeps its value until the next one, where it jumps.
- In a loop the last key moves on to the first one of the next round (for `root`: to the first one plus `travel`), so a round has no seam of its own. Without `loop` the value before the first key is that of the first, after the last that of the last.
- To stand still for a while, write the same value in two keys.

`order`: a list of `{ "ms", "moves" }`, times as for keys. From `ms` until the next entry, the order is that of `parts` with the `moves` made one after another; `"moves": []` is the order of `parts` again. Entries do not add up, and before the first entry, in every round, the order is that of `parts`. A move takes `part` and puts it directly in front of (`over`) or directly behind (`under`) another part; give one of the two.

### Motion blur

A part with a `long` above 0 is drawn smeared along the way it came in the last `long` ms, as seen from the body: that the whole character moves on (`root`) does not count. Everything else stays sharp, and so does a part while its `long` is 0, such as a leg while its foot is on the ground. A motion that plays once has no movement before its start, and is sharp once it is over.

30 ms is right for the limbs of a run; a slow walk looks better with little or none. The player can leave it out (`player.blur`).

## Together

A motion fits a character when the character has every bone, every part and every `loose` name that the motion names, and what the motion does to a part is possible with it (`hems` needs a skirt, `stretch` parts on one bone). Otherwise that is an error in the motion.

## What it cannot do

- Turn a picture over. A character that faces left needs pictures of its own where it is not symmetrical; a program that draws it can mirror the finished picture.
- Bend one finished picture of the whole character (a breath, a sigh), or blink.
- Move cloth or hair by itself: nothing here is worked out from what was before. What comes later is written in the keys, or by the motion tool.
- Push a skirt with anything but two thighs: one that goes far below the knee does not see the shin.
- Smear the character along its way across the page.

## Errors

An error says the field and what is wrong with it, such as

```
skeleton.bones[2].parent: there is no bone "thigj"
parts[0].picture: there is no picture "leg" in pictures
motion.bones.tail: the character has no such bone
parts[4].skirt.legs[0]: there is no bone "thihg"
```

Text that is not JSON at all has the line and column instead of a field: `line 3, column 7: expected a value`.
