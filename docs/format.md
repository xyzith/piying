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

`pictures`: a name for each picture → its file, a plain file name without a folder. Where the files are is up to the program that loads the character.

`parts`, from **back to front**, at least one:

| Field | |
|---|---|
| `name` | Its name; `order` in a motion names it so. No two the same. |
| `picture` | A name in `pictures`. Several parts may use one picture. |
| `bones` | One bone: the part is fixed to it. Two, the second hanging on the first: the part is one whole limb and bends where the second has its joint (knee, elbow). |
| `joint` | Where the joint of the first bone is on the picture. |
| `bend` | Only with two bones, and needed there: the length of the stretch in which the limb bends, half of it on each side of the second joint. At least as long as the limb is thick, or the inner side folds at a right angle. |
| `points` | The mesh: x, y of each point on the picture, in its px. 3 to 65535 points. |
| `triangles` | Three point numbers each, counted from 0. What no triangle covers is not drawn. |

A picture has the size of the character: one px of it is one px of the skeleton. On a picture of a limb, the second joint is at `joint` plus the second bone's `at`. Give a limb rows of points across it, close together (a few px) where it bends.

In the bend the middle line of the limb is an arc that runs smoothly into both halves, and the limb keeps its thickness. Angles between two bones beyond 180 degrees turn the other way round.

## Motion

| Field | |
|---|---|
| `ms` | How long it takes (one round, if it loops), more than 0. |
| `loop` | `true`: over and over. Left out or `false`: once, and it stays at its end. |
| `travel` | Only with `loop`: how far each round starts from the one before, in `unit`s. Left out: it stays on the spot. |
| `root` | Keys for where the whole character is, `to` in `unit`s. Left out: [0, 0]. |
| `bones` | Bone name → keys for its `angle`, in degrees **on top of its angle at rest**. A bone that is not named stays at rest. |
| `order` | Times at which parts change places. Left out: always as in `parts`. |

Keys are a list, at least one, each later than the one before:

- `ms`: when, from 0. At most the motion's `ms`; less than it in a loop, where that moment is already the start of the next round.
- Between two keys the value moves evenly from one to the other. With `"hold": true` a key keeps its value until the next one, where it jumps.
- In a loop the last key moves on to the first one of the next round (for `root`: to the first one plus `travel`), so a round has no seam of its own. Without `loop` the value before the first key is that of the first, after the last that of the last.
- To stand still for a while, write the same value in two keys.

`order`: a list of `{ "ms", "moves" }`, times as for keys. From `ms` until the next entry, the order is that of `parts` with the `moves` made one after another; `"moves": []` is the order of `parts` again. Entries do not add up, and before the first entry, in every round, the order is that of `parts`. A move takes `part` and puts it directly in front of (`over`) or directly behind (`under`) another part; give one of the two.

## Together

A motion fits a character when the character has every bone and every part the motion names. Otherwise that is an error in the motion.

## Errors

An error says the field and what is wrong with it, such as

```
skeleton.bones[2].parent: there is no bone "thigj"
parts[0].picture: there is no picture "leg" in pictures
motion.bones.tail: the character has no such bone
```

Text that is not JSON at all has the line and column instead of a field: `line 3, column 7: expected a value`.
