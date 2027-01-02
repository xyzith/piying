/** The Rust library (crates/piying-wasm), loaded once for the page. */

interface Exports {
	memory: WebAssembly.Memory;
	alloc(len: number): number;
	load(
		character: number,
		characterLen: number,
		motion: number,
		motionLen: number,
	): number;
	unload(loaded: number): void;
	pose(loaded: number, ms: number): void;
	message_at(loaded: number): number;
	message_len(loaded: number): number;
	root_at(loaded: number): number;
	points_at(loaded: number): number;
	points_len(loaded: number): number;
	joints_at(loaded: number): number;
	joints_len(loaded: number): number;
	order_at(loaded: number): number;
	order_len(loaded: number): number;
	trail(loaded: number, ms: number): void;
	trail_parts_at(loaded: number): number;
	trail_parts_len(loaded: number): number;
	trail_points_at(loaded: number): number;
	trail_points_len(loaded: number): number;
}

/** How the character is at one time. `root` is to be added to every place. */
export interface Pose {
	/** Where the character is, over all rounds. */
	root: [x: number, y: number];
	/** x, y of the points of all parts, part after part as in the file. */
	points: Float32Array<ArrayBuffer>;
	/** The parts' numbers from back to front. */
	order: Uint32Array<ArrayBuffer>;
	/** x, y of the joint of each bone. */
	joints: Float32Array<ArrayBuffer>;
}

/** How many earlier times `trail` gives for each part: `Trail::STEPS`. */
export const STEPS = 8;

let rust: Promise<Exports> | undefined;

async function start(): Promise<Exports> {
	const url = new URL("./piying.wasm", import.meta.url);
	const response = await fetch(url);
	if (!response.ok) throw new Error(`${url} answered ${response.status}`);
	const { instance } = await WebAssembly.instantiate(
		await response.arrayBuffer(),
	);
	return instance.exports as unknown as Exports;
}

/** The library, fetched once; after a failure the next call fetches it anew. */
export function library(): Promise<Exports> {
	rust ??= start().catch((error) => {
		rust = undefined;
		throw error;
	});
	return rust;
}

/** A character and a motion in the memory of the Rust library. */
export class Loaded {
	static readonly #unused = new FinalizationRegistry<() => void>((unload) =>
		unload(),
	);
	readonly #rust: Exports;
	readonly #at: number;

	/** Throws an error that names the field when something is wrong in the texts. */
	constructor(rust: Exports, character: string, motion: string) {
		const give = (text: string): [at: number, len: number] => {
			const bytes = new TextEncoder().encode(text);
			const at = rust.alloc(bytes.length);
			new Uint8Array(rust.memory.buffer).set(bytes, at);
			return [at, bytes.length];
		};
		const at = rust.load(...give(character), ...give(motion));
		this.#rust = rust;
		this.#at = at;
		const message = new Uint8Array(
			rust.memory.buffer,
			rust.message_at(at),
			rust.message_len(at),
		);
		if (message.length) {
			const text = new TextDecoder().decode(message);
			rust.unload(at);
			throw new Error(text);
		}
		Loaded.#unused.register(this, () => rust.unload(at));
	}

	pose(ms: number): Pose {
		const rust = this.#rust;
		const at = this.#at;
		rust.pose(at, ms);
		const [x = 0, y = 0] = new Float64Array(rust.memory.buffer, rust.root_at(at), 2);
		return {
			root: [x, y],
			points: this.#pairs(rust.points_at(at), rust.points_len(at)),
			order: this.#numbers(rust.order_at(at), rust.order_len(at)),
			joints: this.#pairs(rust.joints_at(at), rust.joints_len(at)),
		};
	}

	/** Where the points of each blurred part were shortly before, the latest time first. */
	trail(ms: number): { parts: Uint32Array; points: Float32Array } {
		const rust = this.#rust;
		const at = this.#at;
		rust.trail(at, ms);
		return {
			parts: this.#numbers(rust.trail_parts_at(at), rust.trail_parts_len(at)),
			points: this.#pairs(rust.trail_points_at(at), rust.trail_points_len(at)),
		};
	}

	// Copies: the memory is used again for the next pose, and moves when it grows.
	#pairs(at: number, len: number) {
		return new Float32Array(this.#rust.memory.buffer, at, len * 2).slice();
	}

	#numbers(at: number, len: number) {
		return new Uint32Array(this.#rust.memory.buffer, at, len).slice();
	}
}
