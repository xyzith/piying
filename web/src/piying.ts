/** The web player. How to use it: README.md. */

export {
	type CharacterFile,
	load,
	type MotionFile,
	type Puppet,
	type Source,
	type Sources,
} from "./load.js";
export { Player, type PlayerOptions, type View } from "./player.js";
export type { Pose } from "./wasm.js";
