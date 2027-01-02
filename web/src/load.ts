import { Loaded, library, type Pose, STEPS } from "./wasm.js";

/** The fields of a character (docs/format.md) that drawing it needs. */
export interface CharacterFile {
	skeleton: { unit: number; bones: { name: string; parent?: string }[] };
	pictures: Record<string, string>;
	parts: {
		name: string;
		picture: string;
		points: number[];
		triangles: number[];
	}[];
}

/** The fields of a motion (docs/format.md) that playing it needs. */
export interface MotionFile {
	motion: { ms: number; loop?: boolean };
}

/** A file to fetch, or its text. */
export type Source = { url: string } | { text: string };

export interface Sources {
	character: Source;
	/** Left out: the motion is in the character's file. */
	motion?: Source;
	/** The folder of the pictures; left out, that of the character's `url`. */
	pictures?: string;
}

/** A character with its pictures and a motion, ready to play. */
export class Puppet {
	readonly character: CharacterFile;
	readonly motion: MotionFile;
	/** The picture of each part. */
	readonly images: readonly HTMLImageElement[];
	readonly #loaded: Loaded;

	constructor(
		character: CharacterFile,
		motion: MotionFile,
		images: readonly HTMLImageElement[],
		loaded: Loaded,
	) {
		this.character = character;
		this.motion = motion;
		this.images = images;
		this.#loaded = loaded;
	}

	/** How it is `ms` after the start of the motion. */
	pose(ms: number): Pose {
		return this.#loaded.pose(ms);
	}

	/** Where the points of the parts blurred at `ms` were shortly before: part number → places. */
	trail(ms: number): Map<number, Float32Array> {
		const { parts, points } = this.#loaded.trail(ms);
		let from = 0;
		return new Map(
			Array.from(parts, (part) => {
				const len = (this.character.parts[part]?.points.length ?? 0) * STEPS;
				from += len;
				return [part, points.subarray(from - len, from)];
			}),
		);
	}
}

async function read(source: Source): Promise<string> {
	if ("text" in source) return source.text;
	const response = await fetch(source.url);
	if (!response.ok)
		throw new Error(`${source.url} answered ${response.status}`);
	return response.text();
}

async function picture(name: string, url: URL): Promise<HTMLImageElement> {
	const image = new Image();
	// WebGL takes a picture from another site only when that site allows it.
	image.crossOrigin = "anonymous";
	image.src = url.href;
	try {
		await image.decode();
	} catch {
		throw new Error(`pictures.${name}: could not load ${url}`);
	}
	return image;
}

/**
 * Loads a character, its pictures and a motion. An error in them rejects with a
 * message that names the field.
 */
export async function load(sources: Sources): Promise<Puppet> {
	const { character, motion } = sources;
	const text = read(character);
	const [characterText, motionText, rust] = await Promise.all([
		text,
		motion ? read(motion) : text,
		library(),
	]);
	const loaded = new Loaded(rust, characterText, motionText);
	// The Rust library has checked every field of both by now.
	const file: CharacterFile = JSON.parse(characterText);
	const folder = new URL(
		sources.pictures ?? ("url" in character ? character.url : ""),
		document.baseURI,
	);
	const images = new Map(
		await Promise.all(
			Object.entries(file.pictures).map(
				async ([name, plain]) =>
					[
						name,
						await picture(name, new URL(encodeURIComponent(plain), folder)),
					] as const,
			),
		),
	);
	return new Puppet(
		file,
		JSON.parse(motionText),
		file.parts.map((part) => images.get(part.picture) as HTMLImageElement),
		loaded,
	);
}
