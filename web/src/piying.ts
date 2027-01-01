/** The web player. How to use it: README.md. */

export type { View } from "./drawing.js";
export {
	type CharacterFile,
	load,
	type MotionFile,
	type Puppet,
	type Source,
	type Sources,
} from "./load.js";
export { Player, type PlayerOptions } from "./player.js";
export type { Pose } from "./wasm.js";
