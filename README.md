# piying

皮影, shadow puppetry: plays 2D characters made of flat pieces on a skeleton. A motion holds the angles of the joints, not the finished places of the points, so it is small and serves every character with the same bones.

The skeleton is worked out in one place, a Rust library without dependencies. Native programs use it directly, the web player runs the same code as WebAssembly.

- [docs/format.md](docs/format.md): the format of characters and motions.
- `crates/piying`: character + motion + time → where every point of every part is, and which part is in front. No drawing, files or clock.
- `crates/piying-tool`: makes runs and walks from a few numbers, cuts out the pieces, and checks that no foot slides: [docs/tool.md](docs/tool.md).
- `web/src`: the web player. Loads, keeps the time, draws with WebGL. No dependencies.
- `web/demo`: the demo page: a dummy of plain shapes, made by a script, walks or runs along the ground.

## The demo

Needs Node 22 and Rust (rustup installs the version in `rust-toolchain.toml`).

```bash
npm ci
npm run demo   # builds dist/ and serves it at http://127.0.0.1:8377/
```

`dist/` holds static files; any web server can serve them.

## In Rust

```rust
let puppet = Puppet::new(Character::parse(&character_json)?, Motion::parse(&motion_json)?)?;
let mut pose = Pose::default();
puppet.pose(ms, &mut pose);
// pose.root: where the character is, [x, y]. Add it to every point.
// pose.points: [x, y] of all points, part after part as in the file (puppet.character().parts()).
// pose.order: the parts' numbers from back to front.
```

`cargo run --example pose -- CHARACTER.json MOTION.json MS…` prints one line of JSON for each time: `{"ms":500,"root":[x,y],"points":[x,y,x,y,…],"order":[2,0,1,…]}`.

## On a page

`dist/piying.js` is an ES module; `dist/piying.wasm` has to lie next to it.

```js
import { load, Player } from "./piying.js";

const puppet = await load({
  character: { url: "dummy/character.json" }, // pictures come from the same folder
  motion: { url: "walk.json" }, // left out: the motion is in the character's file
});
// Or text you already have. `pictures` is the folder of the pictures, needed with text:
// load({ character: { text }, motion: { text }, pictures: "dummy/" })
```

`load` rejects with an `Error` whose message names the wrong field.

`puppet.pose(ms)` is what the Rust library works out, in the same numbers: `{ root, points, order }` (`root` [x, y], `points` a `Float32Array`, `order` a `Uint32Array`), and `joints`, the x, y of each bone's joint. Like `points`, `joints` are to be added to `root`. `puppet.character` and `puppet.motion` are the parsed files.

```js
const player = new Player(puppet, canvas, {
  view: { x: -200, y: -440, width: 400, height: 480 }, // what the canvas shows, in px of the character
  follow: true, // the view goes along with root's x
  ondraw(pose, view) {}, // after each picture, with the view it shows
});
player.play();
player.pause();
player.paused; // true at first and after a motion that plays once
player.speed = 0.25; // 1 = as the motion says
player.time; // ms since the start, over all rounds; set it to go there
player.step(1000 / 24); // pauses, and goes on by so many ms
player.destroy();
```

The canvas has the size the page gives it; the view is as big as fits, in the middle.
