// Native against WebAssembly: a difference between the two would hardly be seen.
import { writeFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import {
	difference,
	nativePoses,
	openStage,
	type Pose,
	poses,
	sampleCharacter,
	sampleMotion,
	samplePictures,
	serve,
	spread,
	stage,
} from "./piying";

// The first native run may have to build it.
test.describe.configure({ timeout: 180_000 });

function expectSame(native: Pose[], web: Pose[]) {
	expect(native).toHaveLength(web.length);
	for (const [i, pose] of native.entries()) {
		expect(difference(pose, web[i]), `time ${i}`).toBeLessThanOrEqual(0.01);
		expect(web[i].order, `order at time ${i}`).toEqual(pose.order);
	}
}

test("holds, bends and changes of order are the same in Rust and in the browser [FOX-377 AC2]", async ({
	page,
}, testInfo) => {
	await openStage(page);
	await serve(page, "sample", samplePictures());
	const [character, motion] = [sampleCharacter(), sampleMotion()];
	const view = { x: -200, y: -400, width: 400, height: 420 };
	await stage(page, character, motion, "sample/", view);
	// Every 20 ms, so also exactly on the keys; then the same in the next round.
	const times = spread(motion.motion.ms, 60);
	times.push(...times.map((t) => t + motion.motion.ms));
	const web = await poses(page, times);

	// The data does what it is here for.
	const at = (ms: number) => web[times.indexOf(ms)];
	expect(at(280).order).toEqual([0, 1, 2]);
	expect(at(300).order).toEqual([0, 2, 1]);
	expect(at(700).order).toEqual([2, 0, 1]);
	expect(at(1000).order).toEqual([0, 1, 2]);
	expect(difference(at(480), at(500))).toBeGreaterThan(50);

	const [c, m] = ["character.json", "motion.json"].map((name) =>
		testInfo.outputPath(name),
	);
	await writeFile(c, JSON.stringify(character));
	await writeFile(m, JSON.stringify(motion));
	expectSame(await nativePoses(c, m, times), web);
});
