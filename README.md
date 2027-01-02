# piying

皮影, shadow puppetry: plays 2D characters made of flat pieces on a skeleton. A motion holds the angles of the joints, not the finished places of the points, so it is small and serves every character with the same bones.

The skeleton is worked out in one place, a Rust library without dependencies. Native programs use it directly, the web player runs the same code as WebAssembly.

- [docs/format.md](docs/format.md): the format of characters and motions.
- `crates/piying`: character + motion + time → where every point of every part is, and which part is in front. No drawing, files or clock.
- `crates/piying-tool`: makes runs and walks from a few numbers, other movements from poses written by hand, cuts out the pieces, and checks that no foot slides: [docs/tool.md](docs/tool.md).
- `web/src`: the web player. Loads, keeps the time, draws. No dependencies. The Rust library lies there compiled, as `piying.wasm`, so [other repos](#from-another-repo) need no Rust.
- `web/src/painter.ts`: the player's drawing with WebGL, which other programs can use [by itself](#only-the-drawing).
- `web/demo`: the demo page: a dummy of plain shapes with a skirt and a tail, made by a script, walks or runs along the ground.

## The demo

Needs Node 22 and Rust (rustup installs the version in `rust-toolchain.toml`).

```bash
npm ci
npm run demo   # builds dist/ and serves it at http://127.0.0.1:8377/
```

`dist/` holds static files; any web server can serve them.

After a change in `crates/piying` or `crates/piying-wasm`, `npm run build:wasm` compiles `web/src/piying.wasm` again and writes down in `web/src/piying.wasm.sources` which sources it was made from. Commit both; the unit tests fail as long as they do not fit the sources.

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
player.blur = false; // leaves out the motion's blur; true at first
player.time; // ms since the start, over all rounds; set it to go there
player.step(1000 / 24); // pauses, and goes on by so many ms
player.destroy();
```

The canvas has the size the page gives it; the view is as big as fits, in the middle.

A motion can show other parts from a certain time on, or none in some place: `order` has only those that are drawn then. `puppet.trail(ms)` gives the places that motion blur smears over: part number → its points at 8 moments, one after the other, the latest first.

The pictures of all players on a page are drawn with one WebGL context. `new Player` throws an `Error` where the browser has no WebGL 2.

## Only the drawing

`web/src/painter.ts` (built: `dist/painter.js`) draws pictures on meshes and knows nothing of skeletons, files or WebAssembly. It is one file that imports nothing.

```js
import { painter } from "./painter.js";

// A picture (an <img> that is loaded) and its mesh.
const piece = {
  img,
  points: [0, 0, 80, 0, 0, 60, 80, 60], // x, y of each point in the picture, in its pixels
  triangles: [0, 1, 2, 1, 3, 2], // three point numbers each
};

// A bitmap of the canvas's size that shows the view: 400 × 300 px from 0, 0.
const bitmap = painter().draw(canvas, { width: 400, height: 300 }, [
  // From back to front.
  { piece }, // without `to` it lies where the picture has it
  { piece, to: [100, 50, 180, 50, 100, 110, 180, 110], alpha: 0.5 }, // x, y of each point in the view
  { piece, to, trail }, // smeared from where it was: x, y of all points at each earlier moment, the latest first
]);
canvas.getContext("bitmaprenderer").transferFromImageBitmap(bitmap);
```

- `painter()` gives the one painter of the page, with the page's only WebGL context; any number of canvases show what it drew. Call it for every picture instead of keeping it: when the browser took the context away, it gives a new one.
- It gives `undefined` where there is no WebGL 2. What to do then is up to you.
- `draw(size, view, layers)`: `size` is the `width` and `height` of the bitmap in pixels, at least 1. The view (`x` and `y` are 0 when left out) is shown as big as fits, in the middle; what lies outside it is cut off, and the rest of the bitmap is transparent. `alpha` is 1 when left out.
- Pictures and meshes stay on the graphics card, one for each `piece` object, so keep using the same objects and do not change them. `painter()?.free(pieces)` drops those of some pieces; drawn again, they are loaded again.
- `painter().canvas` gets the event `webglcontextlost` when the browser takes the context away: the time to draw again what stands still.

## From another repo

There is no built package: your own `tsc` or bundler compiles the source files. Install the repo at a commit (`git ls-remote https://github.com/xyzith/piying main` prints the newest one); neither this nor the rest needs Rust:

```bash
npm install git+https://github.com/xyzith/piying.git#REV
```

Take `piying/web/src/piying.ts` for the player, or `piying/web/src/painter.ts` for only the drawing.

- A bundler that knows `new URL("./piying.wasm", import.meta.url)` finds the WebAssembly by itself.
- When plain `tsc` makes the files for the browser, import by the relative path, with `rewriteRelativeImportExtensions` on:

  ```ts
  import { load, Player } from "../node_modules/piying/web/src/piying.ts";
  ```

  name the files in `tsconfig.json`, for `tsc` writes no JavaScript for what it only finds in `node_modules`:

  ```json
  "include": ["src/**/*.ts", "node_modules/piying/web/src/*.ts"]
  ```

  and copy `node_modules/piying/web/src/piying.wasm` next to the `wasm.js` that it wrote. Only `painter.ts` needs neither the other files nor the copy.

The server has to send `.wasm` as `application/wasm`.

## License

[MIT](LICENSE)
