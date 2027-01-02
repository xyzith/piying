// The player and the WebGL context it shares with every other one on the page.
import { expect, test } from "@playwright/test";

declare global {
	interface Window {
		/** What a canvas shows, as text. */
		look(canvas: HTMLCanvasElement): string;
		/** What the demo page gives out, as far as it is used here. */
		demo: { player?: { paused: boolean; pause(): void } };
	}
}

test.beforeEach(async ({ page }) => {
	await page.goto("./");
	await page.waitForFunction(() => window.demo.player);
	await page.evaluate(() => {
		window.demo.player!.pause();
		window.look = (canvas) => {
			const { width, height } = canvas;
			const c = new OffscreenCanvas(width, height).getContext("2d")!;
			c.drawImage(canvas, 0, 0);
			return c.getImageData(0, 0, width, height).data.join();
		};
	});
});

test("a paused player draws again when the browser takes the context away [FOX-425 AC3]", async ({
	page,
}) => {
	const same = await page.evaluate(async () => {
		const { painter } = await import(
			new URL("./painter.js", location.href).href
		);
		const canvas = document.querySelector<HTMLCanvasElement>("#puppet")!;
		const before = window.look(canvas);
		// As when the graphics card is gone: the picture goes with it.
		canvas.getContext("bitmaprenderer")!.transferFromImageBitmap(null);
		const empty = window.look(canvas);
		const gone = painter().canvas;
		gone
			.getContext("webgl2")
			.getExtension("WEBGL_lose_context")
			.loseContext();
		while (window.look(canvas) === empty)
			await new Promise((resolve) => setTimeout(resolve, 20));
		return {
			picture: window.look(canvas) === before,
			context: painter().canvas !== gone,
			paused: window.demo.player!.paused,
		};
	});
	expect(same).toEqual({ picture: true, context: true, paused: true });
});
