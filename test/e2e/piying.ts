// Shared by the e2e tests: a page with a player only, native poses, test data.
import { execFile } from "node:child_process";
import { homedir } from "node:os";
import { promisify } from "node:util";
import { crc32, deflateSync } from "node:zlib";
import { expect, type Page } from "@playwright/test";

export type Pair = [number, number];
export type Key = { ms: number; hold?: boolean };
export type Part = {
	name: string;
	picture: string;
	bones: string[];
	joint: Pair;
	bend?: number;
	points: number[];
	triangles: number[];
};
export type Character = {
	skeleton: {
		unit: number;
		bones: { name: string; parent?: string; at: Pair; angle?: number }[];
	};
	pictures: Record<string, string>;
	parts: Part[];
};
export type Move = { part: string; over?: string; under?: string };
export type Motion = {
	motion: {
		ms: number;
		loop?: boolean;
		travel?: Pair;
		root?: (Key & { to: Pair })[];
		bones?: Record<string, (Key & { angle: number })[]>;
		order?: { ms: number; moves: Move[] }[];
	};
};
export type Pose = { root: number[]; points: number[]; order: number[] };
export type View = { x: number; y: number; width: number; height: number };

type Puppet = {
	pose(ms: number): {
		root: ArrayLike<number>;
		points: ArrayLike<number>;
		order: ArrayLike<number>;
	};
};
type Player = { destroy(): void };
declare global {
	interface Window {
		stage?: { player: Player; puppet: Puppet };
	}
}

/** Answers the files of a folder that is not in dist/; any other name there is a 404. */
export async function serve(
	page: Page,
	folder: string,
	files: Record<string, string | Buffer>,
) {
	await page.route(
		(url) => url.pathname.startsWith(`/${folder}/`),
		(route) => {
			const name = new URL(route.request().url()).pathname.split("/").pop()!;
			const body = files[name];
			if (body === undefined) return route.fulfill({ status: 404, body: "" });
			return route.fulfill({
				body,
				contentType: name.endsWith(".png") ? "image/png" : "application/json",
			});
		},
	);
}

// --- A page with nothing but the player's canvas, one px of it = one px of the character

export async function openStage(page: Page) {
	await page.route("**/stage.html", (route) =>
		route.fulfill({
			contentType: "text/html",
			body: "<!doctype html><style>body{margin:0}canvas{display:block}</style>",
		}),
	);
	await page.goto("./stage.html");
}

/** Shows a character given as text, in a canvas of its own. It is paused. */
export async function stage(
	page: Page,
	character: Character,
	motion: Motion,
	pictures: string,
	view: View,
) {
	await page.evaluate(
		async ({ character, motion, pictures, view }) => {
			const { load, Player } = await import(
				new URL("./piying.js", location.href).href
			);
			window.stage?.player.destroy();
			const canvas = document.createElement("canvas");
			canvas.style.width = `${view.width}px`;
			canvas.style.height = `${view.height}px`;
			document.body.replaceChildren(canvas);
			const puppet = await load({
				character: { text: character },
				motion: { text: motion },
				pictures,
			});
			window.stage = {
				puppet,
				player: new Player(puppet, canvas, { view }),
			};
		},
		{
			character: JSON.stringify(character),
			motion: JSON.stringify(motion),
			pictures,
			view,
		},
	);
}

// --- Poses

/** What the WebAssembly in the page works out. Copied at once: the arrays may be reused. */
export const poses = (page: Page, times: number[]): Promise<Pose[]> =>
	page.evaluate(
		(times) =>
			times.map((ms) => {
				const pose = window.stage!.puppet.pose(ms);
				return {
					root: Array.from(pose.root),
					points: Array.from(pose.points),
					order: Array.from(pose.order),
				};
			}),
		times,
	);

export async function nativePoses(
	character: string,
	motion: string,
	times: number[],
): Promise<Pose[]> {
	const { stdout } = await promisify(execFile)(
		"cargo",
		[
			...["run", "--quiet", "--example", "pose", "--", character, motion],
			...times.map(String),
		],
		{
			env: {
				...process.env,
				PATH: `${homedir()}/.cargo/bin:${process.env.PATH}`,
			},
			maxBuffer: 1 << 28,
		},
	);
	const lines: string[] = stdout.trim().split("\n");
	return lines.map((line) => JSON.parse(line));
}

/** The largest difference in x or y of any point, or of the root. */
export function difference(a: Pose, b: Pose) {
	expect(a.points.length).toBe(b.points.length);
	let most = 0;
	for (const field of ["root", "points"] as const)
		a[field].forEach((v, i) => {
			const d = Math.abs(v - b[field][i]);
			// NaN would be lost in a comparison.
			most = Number.isNaN(d) ? Infinity : Math.max(most, d);
		});
	return most;
}

/** `count` times spread evenly over one round. */
export const spread = (ms: number, count: number) =>
	Array.from({ length: count }, (_, i) => (i * ms) / count);

// --- Pictures

/** A PNG of one colour. */
export function plain(width: number, height: number, rgb: number[]) {
	const row = Buffer.concat([
		Buffer.from([0]),
		...Array.from({ length: width }, () => Buffer.from([...rgb, 255])),
	]);
	const head = Buffer.alloc(13);
	head.writeUInt32BE(width, 0);
	head.writeUInt32BE(height, 4);
	head.set([8, 6], 8);
	const chunk = (type: string, body: Buffer) => {
		const named = Buffer.concat([Buffer.from(type), body]);
		const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
		size.writeUInt32BE(body.length);
		sum.writeUInt32BE(crc32(named));
		return Buffer.concat([size, named, sum]);
	};
	return Buffer.concat([
		Buffer.from("\x89PNG\r\n\x1a\n", "latin1"),
		chunk("IHDR", head),
		chunk(
			"IDAT",
			deflateSync(Buffer.concat(Array.from({ length: height }, () => row))),
		),
		chunk("IEND", Buffer.alloc(0)),
	]);
}

// --- Test data

/** A mesh of a whole picture: two points in every row. */
export function strip(width: number, height: number, step: number) {
	const points: number[] = [];
	const triangles: number[] = [];
	const rows = Math.ceil(height / step);
	for (let r = 0; r <= rows; r++) {
		const y = Math.min(r * step, height);
		points.push(0, y, width, y);
		const i = r * 2;
		if (r < rows) triangles.push(i, i + 1, i + 2, i + 1, i + 3, i + 2);
	}
	return { points, triangles };
}

/**
 * A leg of two bones (40 thick, its knee at 0, -110) in front of a body, and a
 * flag on a bone that is turned at rest. New objects each time, so a test may change them.
 */
export const sampleCharacter = (): Character => ({
	skeleton: {
		unit: 200,
		bones: [
			{ name: "pelvis", at: [0, -200] },
			{ name: "thigh", parent: "pelvis", at: [0, 0] },
			{ name: "shin", parent: "thigh", at: [0, 90] },
			{ name: "pole", parent: "pelvis", at: [-10, -100], angle: 25 },
		],
	},
	pictures: { leg: "leg.png", body: "body.png", flag: "flag.png" },
	parts: [
		{
			...{ name: "flag", picture: "flag", bones: ["pole"], joint: [5, 60] },
			...strip(50, 60, 60),
		},
		{
			...{ name: "body", picture: "body", bones: ["pelvis"], joint: [30, 120] },
			...strip(60, 130, 130),
		},
		{
			...{ name: "leg", picture: "leg", bones: ["thigh", "shin"] },
			...{ joint: [20, 20], bend: 44 },
			...strip(40, 220, 4),
		},
	],
});

export const sampleMotion = (): Motion => ({
	motion: {
		...{ ms: 1200, loop: true, travel: [1.5, 0] },
		root: [
			{ ms: 0, to: [0, 0] },
			{ ms: 500, to: [0.75, -0.05] },
		],
		bones: {
			thigh: [
				{ ms: 0, angle: -25 },
				{ ms: 600, angle: 20 },
			],
			shin: [
				{ ms: 100, angle: 10, hold: true },
				{ ms: 500, angle: 90 },
				{ ms: 900, angle: -35 },
			],
			pole: [
				{ ms: 0, angle: 0 },
				{ ms: 800, angle: 130, hold: true },
			],
		},
		order: [
			{ ms: 300, moves: [{ part: "leg", under: "body" }] },
			{
				ms: 700,
				moves: [
					{ part: "flag", over: "leg" },
					{ part: "body", over: "flag" },
				],
			},
			{ ms: 1000, moves: [] },
		],
	},
});

export const samplePictures = () => ({
	"leg.png": plain(40, 220, [0, 160, 0]),
	"body.png": plain(60, 130, [200, 0, 0]),
	"flag.png": plain(50, 60, [0, 0, 200]),
});
