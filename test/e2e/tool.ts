// For the test of piying-tool: running a program, a character of its own,
// and measuring feet from poses. Nothing here uses the tool's own check.
import { execFile } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { expect } from "@playwright/test";
import {
	type Character,
	nativePoses,
	type Pair,
	type Part,
	type Pose,
	plain,
	spread,
} from "./piying";

type Side = "near" | "far";
const SIDES: Side[] = ["near", "far"];
export const RUN = "web/demo/run.numbers.json";

/** The fields of the numbers that the test reads. */
export type Numbers = { ms: number; step: number; ground: number };

// --- Running it

type Result = { code: number; stdout: string; stderr: string };

/** Runs a program to its end, whatever its exit code. */
export const run = (
	file: string,
	args: string[],
	options: { cwd?: string; env?: NodeJS.ProcessEnv } = {},
) =>
	new Promise<Result>((resolve) => {
		execFile(
			file,
			args,
			{ maxBuffer: 1 << 28, ...options },
			(error, stdout, stderr) => {
				const code = typeof error?.code === "number" ? error.code : 1;
				resolve({ code: error ? code : 0, stdout, stderr });
			},
		);
	});

export const readJson = async <T>(path: string): Promise<T> =>
	JSON.parse(await readFile(path, "utf8"));
async function writeJson(path: string, value: unknown) {
	await writeFile(path, JSON.stringify(value));
	return path;
}

// --- Another character: every part on one bone, bare feet, long shins and arms

/** Leg and sole in px, seen from the joint above. */
const BODY = { thigh: 150, shin: 170, upperArm: 95, forearm: 110 };
const SOLE = { heel: [-25, 30], ball: [60, 30], tip: [95, 28] } as const;

export function ballJointed(): Character {
	const pictures: Record<string, string> = {};
	const part = (name: string, size: Pair, joint: Pair, bone = name): Part => {
		pictures[name] = `${name}.png`;
		const [w, h] = size;
		const points = [0, 0, w, 0, 0, h, w, h];
		const triangles = [0, 1, 2, 1, 3, 2];
		return { name, picture: name, bones: [bone], joint, points, triangles };
	};
	/** A segment that reaches around the joints at both of its ends. */
	const segment = (name: string, width: number, length: number) =>
		part(name, [width, length + width], [width / 2, width / 2]);
	/** The mesh is the outline of the foot, so its lowest points are the sole's. */
	const foot = (name: string): Part => ({
		...part(name, [130, 44], [34, 13]),
		points: [
			...[SOLE.heel, SOLE.ball, SOLE.tip],
			...[[92, 18] as const, [20, -12] as const],
			...[[-15, -12] as const, [-32, 8] as const],
		].flatMap(([x, y]) => [x + 34, y + 13]),
		triangles: [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 6],
	});
	const arm = (side: Side) => [
		segment(`hand_${side}`, 20, 30),
		segment(`forearm_${side}`, 22, BODY.forearm),
		segment(`arm_${side}`, 26, BODY.upperArm),
	];
	const leg = (side: Side) => [
		foot(`foot_${side}`),
		segment(`shin_${side}`, 34, BODY.shin),
		segment(`thigh_${side}`, 44, BODY.thigh),
	];
	const bones = (side: Side): Character["skeleton"]["bones"] => [
		{ name: `arm_${side}`, parent: "torso", at: [0, -135] },
		{ name: `forearm_${side}`, parent: `arm_${side}`, at: [0, BODY.upperArm] },
		{ name: `hand_${side}`, parent: `forearm_${side}`, at: [0, BODY.forearm] },
		// The hip is not where the pelvis has its joint.
		{ name: `thigh_${side}`, parent: "pelvis", at: [4, 5] },
		{ name: `shin_${side}`, parent: `thigh_${side}`, at: [0, BODY.thigh] },
		{ name: `foot_${side}`, parent: `shin_${side}`, at: [0, BODY.shin] },
		...Object.entries(SOLE).map(([name, [x, y]]) => ({
			...{ name: `${name}_${side}`, parent: `foot_${side}` },
			at: [x, y] as Pair,
		})),
	];
	return {
		skeleton: {
			unit: BODY.thigh + BODY.shin + SOLE.heel[1],
			bones: [
				{ name: "pelvis", at: [0, -355] },
				{ name: "torso", parent: "pelvis", at: [0, -10] },
				{ name: "neck", parent: "torso", at: [6, -150] },
				{ name: "head", parent: "neck", at: [4, -30] },
				{ name: "hair", parent: "head", at: [-20, -30] },
				...bones("far"),
				...bones("near"),
			],
		},
		pictures,
		parts: [
			...arm("far"),
			...leg("far"),
			...leg("near"),
			part("hair", [30, 110], [15, 10]),
			part("torso", [80, 180], [40, 160]),
			part("neck", [20, 50], [10, 40]),
			part("head", [70, 80], [30, 70]),
			...arm("near"),
		],
	};
}

/** Writes a character and a plain picture for each of its parts; gives the JSON's path. */
export async function writeCharacter(folder: string, character: Character) {
	await mkdir(folder, { recursive: true });
	for (const [i, { picture, points }] of character.parts.entries()) {
		const size = [0, 1].map((xy) =>
			Math.max(...points.filter((_, k) => k % 2 === xy)),
		);
		const png = plain(size[0], size[1], [60 + 9 * i, 120, 220 - 9 * i]);
		await writeFile(join(folder, character.pictures[picture]), png);
	}
	return writeJson(join(folder, "character.json"), character);
}

// --- Measuring

/** Where a part's points are, with the way the character has gone. */
function placed(character: Character, pose: Pose, name: string): Pair[] {
	let from = 0;
	for (const part of character.parts) {
		if (part.name === name)
			return Array.from({ length: part.points.length / 2 }, (_, i) => [
				pose.points[from + 2 * i] + pose.root[0],
				pose.points[from + 2 * i + 1] + pose.root[1],
			]);
		from += part.points.length;
	}
	throw new Error(`no part ${name}`);
}

const height = (points: Pair[]) => -Math.max(...points.map(([, y]) => y));

/** From the soles to the top of the head, standing. */
export async function bodyHeight(path: string, folder: string) {
	await mkdir(folder, { recursive: true });
	const still = await writeJson(join(folder, "still.json"), {
		motion: { ms: 1000 },
	});
	const [{ points }] = await nativePoses(path, still, [0]);
	const ys = points.filter((_, i) => i % 2 === 1);
	return Math.max(...ys) - Math.min(...ys);
}

/** How many samples a round is measured at. */
const SAMPLES = 200;
/** The times of two rounds, so that the seam lies in the middle. */
export const twoRounds = (ms: number) => spread(2 * ms, 2 * SAMPLES);

/** Poses at `twoRounds`, from nothing but the points of the feet. */
function measure(character: Character, poses: Pose[], foot: string) {
	const leg = character.skeleton.unit;
	// As near to the ground as this counts as standing on it.
	const near = leg * 0.005;
	const feet = { near: [] as Pair[][], far: [] as Pair[][] };
	for (const side of SIDES)
		feet[side] = poses.map((pose) => placed(character, pose, `${foot}_${side}`));
	const heights = (side: Side) => feet[side].map(height);
	const down = (side: Side) => heights(side).map((h) => h <= near);
	const [a, b] = [down("near"), down("far")];
	const both = a.map((v, i) => v && b[i]);
	const none = a.map((v, i) => !v && !b[i]);
	return {
		/** How far any point of a foot moves along the ground while it touches it. */
		slide: Math.max(...SIDES.map((side) => longestSlide(feet[side], near))),
		below: -Math.min(...heights("near"), ...heights("far")),
		share: { near: share(a), far: share(b) },
		bothDown: { times: stretches(both), share: share(both) },
		airborne: { times: stretches(none), share: share(none) },
	};
}

function longestSlide(foot: Pair[][], near: number) {
	let most = 0;
	for (let point = 0; point < foot[0].length; point++) {
		let [low, high] = [Infinity, -Infinity];
		for (const points of foot) {
			const [x, y] = points[point];
			if (-y > near) [low, high] = [Infinity, -Infinity];
			else {
				[low, high] = [Math.min(low, x), Math.max(high, x)];
				most = Math.max(most, high - low);
			}
		}
	}
	return most;
}

const share = (flags: boolean[]) =>
	flags.slice(0, SAMPLES).filter(Boolean).length / SAMPLES;
/** How often in one round it begins to be so. */
const stretches = (flags: boolean[]) =>
	flags.slice(SAMPLES).filter((v, i) => v && !flags[SAMPLES + i - 1]).length;

/** What holds for every run that the tool makes, for the numbers it was made from. */
export function expectRun(
	character: Character,
	poses: Pose[],
	numbers: Numbers,
	body: number,
	foot: string,
) {
	const leg = character.skeleton.unit;
	const found = measure(character, poses, foot);
	expect(found.slide, "slide in px").toBeLessThanOrEqual(body * 0.01);
	expect(found.below, "px below the ground").toBeLessThanOrEqual(leg * 0.005);
	expect(found.airborne.times, "times both feet are up").toBe(2);
	expect(found.airborne.share).toBeGreaterThan(0.1);
	expect(found.bothDown.share, "both feet down").toBe(0);
	for (const side of SIDES)
		expect(
			Math.abs(found.share[side] - numbers.ground),
			`${side} foot is down for ${found.share[side]} of the round`,
		).toBeLessThan(0.06);
	// One round goes two steps.
	const way = poses[SAMPLES].root[0] - poses[0].root[0];
	expect(Math.abs(way / leg - 2 * numbers.step)).toBeLessThan(0.02);
}
