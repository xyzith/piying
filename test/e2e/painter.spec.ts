// The drawing by itself: a page that loads dist/painter.js and nothing else of piying.
import { expect, type Page, test } from "@playwright/test";
import { strip } from "./piying";

type Rgb = [number, number, number];
/** A mesh on a picture made of equal cells of one colour each, row by row. */
type PieceData = {
	width: number;
	height: number;
	cells: Rgb[][];
	points: number[];
	triangles: number[];
};
type Size = { width: number; height: number };
type View = Size & { x?: number; y?: number };
type Drawn = {
	size: Size;
	view: View;
	/** From back to front; `piece` is a name given to `makePieces`. */
	layers: { piece: string; to?: number[]; alpha?: number }[];
};

type Piece = {
	img: HTMLImageElement;
	points: number[];
	triangles: number[];
};
type Painter = {
	canvas: EventTarget;
	draw(size: Size, view: View, layers: object[]): ImageBitmap;
	free(pieces: Piece[]): void;
};
declare global {
	interface Window {
		painter: () => Painter | undefined;
		pieces: Record<string, Piece>;
		/** Every WebGL context made on the page. */
		contexts: Set<WebGL2RenderingContext>;
	}
}

const RED: Rgb = [220, 30, 20];
const GREEN: Rgb = [10, 170, 40];
const BLUE: Rgb = [30, 60, 210];
const YELLOW: Rgb = [240, 200, 0];

/** The corners of a rectangle: left and right above, left and right below. */
const box = (x: number, y: number, width: number, height: number) => [
	...[x, y, x + width, y],
	...[x, y + height, x + width, y + height],
];

/** A whole picture on a mesh of two triangles. */
const sheet = (width: number, height: number, cells: Rgb[][]): PieceData => ({
	...{ width, height, cells },
	...strip(width, height, height),
});

/** A colour in each quarter. */
const FOUR = sheet(80, 60, [
	[RED, GREEN],
	[BLUE, YELLOW],
]);

/** An empty page that counts its WebGL contexts, or has no WebGL at all. */
async function openPage(page: Page, { webgl = true } = {}) {
	await page.addInitScript((webgl) => {
		window.contexts = new Set();
		for (const { prototype } of [HTMLCanvasElement, OffscreenCanvas]) {
			const real = prototype.getContext as (...args: unknown[]) => unknown;
			Object.assign(prototype, {
				getContext(this: unknown, type: string, ...rest: unknown[]) {
					const isWebgl = type.includes("webgl");
					if (isWebgl && !webgl) return null;
					const context = real.call(this, type, ...rest);
					if (isWebgl && context)
						window.contexts.add(context as WebGL2RenderingContext);
					return context;
				},
			});
		}
	}, webgl);
	await page.route("**/painter.html", (route) =>
		route.fulfill({ contentType: "text/html", body: "<!doctype html>" }),
	);
	await page.goto("./painter.html");
	await page.evaluate(async () => {
		const url = new URL("./painter.js", location.href).href;
		window.painter = (await import(url)).painter;
	});
}

const makePieces = (page: Page, pieces: Record<string, PieceData>) =>
	page.evaluate(async (pieces) => {
		window.pieces = {};
		for (const [name, piece] of Object.entries(pieces)) {
			const { width, height, cells, points, triangles } = piece;
			const canvas = document.createElement("canvas");
			Object.assign(canvas, { width, height });
			const c = canvas.getContext("2d")!;
			const [w, h] = [width / cells[0].length, height / cells.length];
			cells.forEach((row, y) => {
				row.forEach((rgb, x) => {
					c.fillStyle = `rgb(${rgb})`;
					c.fillRect(x * w, y * h, w, h);
				});
			});
			const img = new Image();
			img.src = canvas.toDataURL();
			await img.decode();
			window.pieces[name] = { img, points, triangles };
		}
	}, pieces);

/** Draws each on a canvas of its own, and reads them all after the last one is drawn. */
async function draw(page: Page, ...drawn: Drawn[]) {
	const pictures = await page.evaluate((drawn) => {
		const canvases = drawn.map(({ size, view, layers }) => {
			const canvas = document.createElement("canvas");
			Object.assign(canvas, size);
			document.body.append(canvas);
			const bitmap = window.painter()!.draw(
				canvas,
				view,
				layers.map(({ piece, ...rest }) => ({
					piece: window.pieces[piece],
					...rest,
				})),
			);
			canvas.getContext("bitmaprenderer")!.transferFromImageBitmap(bitmap);
			return canvas;
		});
		return canvases.map((canvas) => {
			const { width, height } = canvas;
			const c = new OffscreenCanvas(width, height).getContext("2d")!;
			c.drawImage(canvas, 0, 0);
			// As text: long arrays take seconds to hand over.
			return { width, text: c.getImageData(0, 0, width, height).data.join() };
		});
	}, drawn);
	return pictures.map(({ width, text }) => {
		const data = text.split(",").map(Number);
		return {
			data,
			/** r, g, b, a at a pixel. */
			at: (x: number, y: number) =>
				data.slice((y * width + x) * 4, (y * width + x) * 4 + 4),
		};
	});
}

function expectColor(actual: number[], expected: number[], where: string) {
	const [r, g, b, a = 255] = expected;
	const far = [r, g, b, a].some((v, i) => Math.abs(v - actual[i]) > 2);
	expect(far, `${where}: ${actual}, expected ${[r, g, b, a]}`).toBe(false);
}

type Picture = Awaited<ReturnType<typeof draw>>[number];
function expectColors(
	picture: Picture,
	expected: [x: number, y: number, color: number[]][],
) {
	for (const [x, y, color] of expected)
		expectColor(picture.at(x, y), color, `pixel ${x}, ${y}`);
}

/** Two pieces, for tests that draw the same twice. */
async function makeTwo(page: Page): Promise<Drawn> {
	await makePieces(page, {
		four: FOUR,
		red: sheet(50, 50, [[RED]]),
	});
	const size = { width: 100, height: 80 };
	const layers = [
		{ piece: "four" },
		{ piece: "red", to: box(50, 40, 40, 30), alpha: 0.5 },
	];
	return { size, view: size, layers };
}

test("without WebGL 2 there is no painter [FOX-425 AC1]", async ({ page }) => {
	await openPage(page, { webgl: false });
	expect(await page.evaluate(() => window.painter() === undefined)).toBe(true);
});

test("20 canvases show what each was given, with one WebGL context [FOX-425 AC3]", async ({
	page,
}) => {
	await openPage(page);
	const all = Array.from({ length: 20 }, (_, i) => {
		const left: Rgb = [i * 12, 255 - i * 12, (i * 71) % 256];
		const right: Rgb = [255 - i * 12, (i * 71) % 256, i * 12];
		const size = { width: 60 + i * 9, height: 150 - i * 4 };
		return { name: `own ${i}`, left, right, size };
	});
	await makePieces(page, {
		shared: sheet(20, 20, [[YELLOW]]),
		...Object.fromEntries(
			all.map(({ name, left, right }) => [name, sheet(40, 40, [[left, right]])]),
		),
	});
	const pictures = await draw(
		page,
		...all.map(({ name, size }, i) => ({
			size,
			view: size,
			layers: [
				{ piece: name, to: box(0, 0, size.width, size.height) },
				{ piece: "shared", to: box(5 + i, 5 + i, 20, 20) },
			],
		})),
	);
	expect(pictures).toHaveLength(20);
	for (const [i, { name, left, right, size }] of all.entries()) {
		const { width, height } = size;
		const { at } = pictures[i];
		const [quarter, low] = [Math.round(width / 4), height - 10];
		expectColor(at(quarter, low), left, `${name}, left`);
		expectColor(at(width - quarter, low), right, `${name}, right`);
		expectColor(at(15 + i, 15 + i), YELLOW, `${name}, the shared piece`);
	}
	expect(await page.evaluate(() => window.contexts.size)).toBe(1);
});

test("after the browser took the context away the next picture is drawn again [FOX-425 AC3]", async ({
	page,
}) => {
	await openPage(page);
	const drawn = await makeTwo(page);
	const [before] = await draw(page, drawn);
	expectColors(before, [[20, 45, BLUE]]);
	await page.evaluate(async () => {
		const { canvas } = window.painter()!;
		const lost = new Promise((resolve) =>
			canvas.addEventListener("webglcontextlost", resolve, { once: true }),
		);
		const [context] = window.contexts;
		context.getExtension("WEBGL_lose_context")!.loseContext();
		await lost;
	});
	const [after] = await draw(page, drawn);
	expect(after.data).toEqual(before.data);
});
