// The demo page looks as it did at the last commit before the drawing became a module of its own.
import { execFile } from "node:child_process";
import { mkdir, mkdtemp, rm, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { expect, type Page, test } from "@playwright/test";
import { spread } from "./piying";

declare global {
	interface Window {
		demo: {
			player: { time: number };
			puppet: { motion: { motion: { ms: number } } };
		};
	}
}

const BEFORE = "307ba3e";

// It builds that commit, cargo and all.
test.describe.configure({ timeout: 600_000 });

/** Builds the old version in `folder` and returns its dist/. */
async function buildBefore(folder: string) {
	const source = join(folder, "source");
	await mkdir(source);
	await symlink(resolve("node_modules"), join(source, "node_modules"));
	const script = `git archive ${BEFORE} | tar -x -C "$1" && cd "$1" && npm run --silent build`;
	await promisify(execFile)(
		"bash",
		["-o", "pipefail", "-c", script, "bash", source],
		{
			// Its own target folder: other tests may be using the repo's.
			env: { ...process.env, CARGO_TARGET_DIR: join(folder, "target") },
			maxBuffer: 1 << 28,
			timeout: 480_000,
		},
	);
	return join(source, "dist");
}

type Picture = { width: number; height: number; data: Buffer };

/** What `canvas#puppet` of a demo page shows at 12 times spread over a round. */
async function pictures(
	page: Page,
	folder: string,
	motion: string,
): Promise<Picture[]> {
	await page.goto(
		`${folder}?character=dummy/character.json&motion=${motion}.json`,
	);
	await page.getByRole("button", { name: "暫停" }).click();
	const ms = await page.evaluate(() => {
		const { puppet } = window.demo;
		return puppet.motion.motion.ms;
	});
	const result: Picture[] = [];
	for (const time of spread(ms, 12)) {
		const { data, ...size } = await page.evaluate((time) => {
			const canvas = document.querySelector<HTMLCanvasElement>("#puppet")!;
			const { width, height } = canvas;
			const c = new OffscreenCanvas(width, height).getContext("2d")!;
			// Drawing and reading in one task: WebGL may forget its picture afterwards.
			window.demo.player.time = time;
			c.drawImage(canvas, 0, 0);
			const { data } = c.getImageData(0, 0, width, height);
			// As text: an array of two million numbers takes seconds to hand over.
			let text = "";
			for (let i = 0; i < data.length; i += 0x8000)
				text += String.fromCharCode(...data.subarray(i, i + 0x8000));
			return { width, height, data: btoa(text) };
		}, time);
		result.push({ ...size, data: Buffer.from(data, "base64") });
	}
	return result;
}

/**
 * The largest difference of any channel of any pixel. Colours are taken times their
 * alpha, as they are shown: a nearly transparent pixel has no exact colour of its own.
 */
function difference(a: Picture, b: Picture) {
	expect([a.width, a.height]).toEqual([b.width, b.height]);
	expect(a.data.length).toBe(a.width * a.height * 4);
	expect(b.data.length).toBe(a.data.length);
	const shown = ({ data }: Picture, i: number, channel: number) =>
		channel === 3
			? data[i + 3]
			: Math.round((data[i + channel] * data[i + 3]) / 255);
	let most = 0;
	for (let i = 0; i < a.data.length; i += 4)
		for (let channel = 0; channel < 4; channel++)
			most = Math.max(
				most,
				Math.abs(shown(a, i, channel) - shown(b, i, channel)),
			);
	return most;
}

/** How many pixels are opaque. */
function opaque({ data }: Picture) {
	let count = 0;
	for (let i = 3; i < data.length; i += 4) if (data[i] === 255) count++;
	return count;
}

test(`walking and running look as at ${BEFORE} [FOX-425 AC4]`, async ({
	page,
}) => {
	const folder = await mkdtemp(join(tmpdir(), "piying-before-"));
	try {
		const dist = await buildBefore(folder);
		await page.route(
			(url) => url.pathname.startsWith("/before/"),
			(route) => {
				const { pathname } = new URL(route.request().url());
				const file = pathname.slice("/before/".length) || "index.html";
				return route.fulfill({ path: join(dist, file) });
			},
		);
		for (const motion of ["walk", "run"]) {
			const before = await pictures(page, "./before/", motion);
			const now = await pictures(page, "./", motion);
			for (const [i, picture] of now.entries()) {
				const name = `${motion}, time ${i} of 12`;
				// The dummy is there, and it moves.
				expect(opaque(before[i]), name).toBeGreaterThan(5000);
				const next = before[(i + 1) % before.length];
				expect(difference(before[i], next), name).toBeGreaterThan(50);

				expect(difference(before[i], picture), name).toBeLessThanOrEqual(2);
			}
		}
	} finally {
		await rm(folder, { recursive: true, force: true });
	}
});
