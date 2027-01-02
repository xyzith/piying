# piying

What it is and how to use it: [README.md](README.md). The format: [docs/format.md](docs/format.md); the motion tool: [docs/tool.md](docs/tool.md). Change them in the same commit as the code they describe.

## Rules

- The skeleton is worked out in `crates/piying` only. TypeScript loads, keeps the time and draws; never work out a place of a point there.
- `crates/piying` touches no screen, file or clock and has no dependencies. Those of `crates/piying-tool` only read and write pictures. `crates/piying-wasm` only passes its numbers on.
- The player has no dependencies, and the repo no WebAssembly packaging tool: `cargo build` and a few exported functions are enough. npm packages are for development only.
- `web/src/piying.wasm` is committed, so that other repos need no Rust. After a change in the Rust it is made from, run `npm run build:wasm` and commit it with the change; `.fox/test-unit` fails otherwise. `dist/` gets the committed file, never a fresh one.
- `web/src/*.ts` is compiled by other repos with their own `tsc`, which may be stricter than ours. Nothing is built for them (no `prepare`).
- `web/src/painter.ts` also serves other repos without the player: it imports nothing and knows no skeleton, file or WebAssembly.
- No npm script may be named `build`, `preinstall`, `install`, `postinstall`, `prepack` or `prepare`: when another repo installs this one from git, npm sees such a name and first installs the development packages here, and if that fails, so does their install.
- Every error in the data names its field.
- The player knows no character. The dummy is made by `web/demo/make-dummy.mjs` when building, its walk and run by the motion tool from `web/demo/*.numbers.json`; nothing they write is committed. Characters belong in the repos that use them.
- Only what is needed now: a field or an option comes with its first user.

## Commands

- `npm run build:wasm`: `web/src/piying.wasm` from the Rust. `npm run build:dist`: everything into `dist/`. `npm run demo`: that, and serve it.
- `.fox/test-unit`: Rust tests, clippy, rustfmt, types, and whether `piying.wasm` fits the Rust.
- `.fox/test-e2e [FILE…]`: builds, then the Playwright tests in Chromium. Both print TAP.

`@playwright/test` is pinned to the version whose Chromium the test machines have; raise it only together with theirs.

## E2E tests

- `test/e2e/*.spec.ts`, each ticket in new files. Helpers that are no tests have another ending (`test/e2e/*.ts`). Test titles carry the ticket and criterion: `… [FOX-42 AC1]`.
- The working directory is the repo's root, `dist/` is built and served at Playwright's `baseURL`; go to `./`. Native numbers come from the `pose` example (README.md), for cargo put `~/.cargo/bin` in `PATH`.
- A test's own characters and pictures: pass them as text to `load` in the page, or answer their URLs with `page.route`.

The demo page, for tests and the browser's console:

- `./` shows the dummy, walking at once. Its files: `dummy/character.json`, `dummy-small/character.json` (same bones, other proportions), `walk.json` and `run.json`, in `dist/`, pictures next to their character. Parts are named `<limb>_near` and `<limb>_far` for `arm`, `leg` and `shoe`, and `torso`, `head`, `skirt`, `tail`. The skirt's legs are `thigh_near` and `thigh_far`; the tail's bones are `tail_1` to `tail_4`, hanging on `pelvis`. The ground is y = 0.
- `./?character=URL&motion=URL` shows those files instead. Without `motion` it is the walk, which moves the tail and the skirt too: a character without them needs a motion of its own.
- Controls, by role and name: button 暫停 / 播放 (one button, named after what it will do), button 放慢 (pressed: a quarter of the speed), button 下一格 (pauses; a frame is 1/24 s), checkbox 顯示骨頭, checkbox 動態模糊 (on at first; also works while paused), combobox 假人 (大, 小), combobox 動作 (走路, 跑步).
- 貼上資料 (a `<details>`): textboxes 角色 and 動作, filled with the text of the files shown, and button 套用, which loads both as text, with the pictures of the file it came from.
- Data with an error: an element with role `alert` shows the message, nothing plays, and the canvas is empty.
- `canvas#puppet` is what the player draws, transparent around the character; the ground (`canvas#ground`) lies behind it and the bones (`canvas#bones`) in front.
- `window.demo` is `{ player, puppet }` of the character shown, both undefined after an error.
