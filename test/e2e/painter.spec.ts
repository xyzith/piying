// The drawing by itself: a page that loads dist/painter.js and nothing else of piying.
import { expect, type Page, test } from "@playwright/test";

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
const CLEAR = [0, 0, 0, 0];

/** The corners of a rectangle: left and right above, left and right below. */
const box = (x: number, y: number, width: number, height: number) => [
	...[x, y, x + width, y],
	...[x, y + height, x + width, y + height],
];

/** A whole picture on a mesh of two triangles. */
const sheet = (width: number, height: number, cells: Rgb[][]): PieceData => ({
	...{ width, height, cells },
	points: box(0, 0, width, height),
	triangles: [0, 1, 2, 1, 3, 2],
});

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

test("pieces lie where their points are told, later ones in front, with painter.js alone [FOX-425 AC1]", async ({
	page,
}) => {
	const requested: string[] = [];
	page.on("request", (request) => {
		const { protocol, pathname } = new URL(request.url());
		if (protocol.startsWith("http")) requested.push(pathname);
	});
	await openPage(page);
	await makePieces(page, {
		four: sheet(80, 60, [
			[RED, GREEN],
			[BLUE, YELLOW],
		]),
		// Three rows of two points.
		bar: {
			...{ width: 40, height: 120, cells: [[BLUE]] },
			points: [0, 0, 40, 0, 0, 60, 40, 60, 0, 120, 40, 120],
			triangles: [0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4],
		},
		red: sheet(50, 50, [[RED]]),
		green: sheet(50, 50, [[GREEN]]),
	});
	const size = { width: 400, height: 300 };
	const red = { piece: "red", to: box(200, 180, 80, 80) };
	const green = { piece: "green", to: box(240, 200, 80, 80) };
	const others = [
		{ piece: "four" },
		// A quarter turn: its top is at the right, its left side above.
		{ piece: "four", to: [300, 50, 300, 130, 240, 50, 240, 130] },
		// Its middle row is pulled 60 to the right.
		{
			piece: "bar",
			to: [20, 150, 60, 150, 80, 210, 120, 210, 20, 270, 60, 270],
		},
	];
	const [greenInFront, redInFront] = await draw(
		page,
		{ size, view: size, layers: [...others, red, green] },
		{ size, view: size, layers: [...others, green, red] },
	);
	for (const picture of [greenInFront, redInFront])
		expectColors(picture, [
			// Without `to`: where the picture has it.
			...([
				[20, 15, RED],
				[60, 15, GREEN],
				[20, 45, BLUE],
				[60, 45, YELLOW],
				[90, 30, CLEAR],
				[40, 70, CLEAR],
			] as [number, number, number[]][]),
			[285, 70, RED],
			[285, 110, GREEN],
			[255, 70, BLUE],
			[255, 110, YELLOW],
			[230, 90, CLEAR],
			[310, 90, CLEAR],
			[40, 155, BLUE],
			[100, 210, BLUE],
			[40, 265, BLUE],
			[50, 210, CLEAR],
			[100, 160, CLEAR],
			// The two that overlap, where they do not.
			[220, 190, RED],
			[300, 270, GREEN],
		]);
	expectColors(greenInFront, [[260, 230, GREEN]]);
	expectColors(redInFront, [[260, 230, RED]]);

	expect(requested).toEqual(["/painter.html", "/painter.js"]);
});

test("the view is as big as fits, in the middle, and cut off outside [FOX-425 AC1]", async ({
	page,
}) => {
	await openPage(page);
	await makePieces(page, {
		red: sheet(50, 50, [[RED]]),
		green: sheet(50, 50, [[GREEN]]),
	});
	const view = { x: 10, y: 20, width: 100, height: 100 };
	const layers = [
		{ piece: "red", to: box(-500, -500, 1000, 1000) },
		// The left upper quarter of the view.
		{ piece: "green", to: box(10, 20, 50, 50) },
	];
	const [wide, tall] = await draw(
		page,
		{ size: { width: 300, height: 200 }, view, layers },
		{ size: { width: 100, height: 300 }, view, layers },
	);
	expectColors(wide, [
		[46, 100, CLEAR],
		[253, 100, CLEAR],
		[54, 4, GREEN],
		[145, 95, GREEN],
		[155, 105, RED],
		[245, 195, RED],
	]);
	expectColors(tall, [
		[50, 96, CLEAR],
		[50, 203, CLEAR],
		[4, 104, GREEN],
		[45, 145, GREEN],
		[55, 155, RED],
		[95, 195, RED],
	]);
});

/** Two pieces, for tests that draw the same twice. */
async function makeTwo(page: Page): Promise<Drawn> {
	await makePieces(page, {
		four: sheet(80, 60, [
			[RED, GREEN],
			[BLUE, YELLOW],
		]),
		red: sheet(50, 50, [[RED]]),
	});
	const size = { width: 100, height: 80 };
	const layers = [
		{ piece: "four" },
		{ piece: "red", to: box(50, 40, 40, 30), alpha: 0.5 },
	];
	return { size, view: size, layers };
}

test("a piece that was freed looks the same when drawn again [FOX-425 AC1]", async ({
	page,
}) => {
	await openPage(page);
	const drawn = await makeTwo(page);
	const [before] = await draw(page, drawn);
	expectColors(before, [[20, 45, BLUE]]);
	await page.evaluate(() => window.painter()!.free([window.pieces.four]));
	const [after] = await draw(page, drawn);
	expect(after.data).toEqual(before.data);
});

test("without WebGL 2 there is no painter [FOX-425 AC1]", async ({ page }) => {
	await openPage(page, { webgl: false });
	expect(await page.evaluate(() => window.painter() === undefined)).toBe(true);
});

test("a piece of alpha 0.5 mixes half and half with the one behind it [FOX-425 AC2]", async ({
	page,
}) => {
	await openPage(page);
	const [back, front]: Rgb[] = [
		[200, 40, 100],
		[20, 180, 60],
	];
	await makePieces(page, {
		back: sheet(60, 60, [[back]]),
		front: sheet(60, 60, [[front]]),
	});
	const size = { width: 100, height: 100 };
	const layers = [
		{ piece: "back" },
		{ piece: "front", to: box(30, 30, 60, 60), alpha: 0.5 },
	];
	const [picture] = await draw(page, { size, view: size, layers });
	expectColors(picture, [
		[15, 15, back],
		[45, 45, [110, 110, 80]],
		[75, 75, [...front, 127.5]],
	]);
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
