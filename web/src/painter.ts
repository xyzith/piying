/**
 * Draws pictures on meshes with WebGL. One painter serves the whole page, since
 * a page may have only a few WebGL contexts; what it drew is handed over as an
 * ImageBitmap, for any canvas to show. This file imports nothing and knows no
 * skeleton: other repos compile it by itself. How to use it: README.md.
 */

/** A picture and its mesh. The painter knows it by the object, so do not change it. */
export interface Piece {
	/** Loaded already. Pieces with the same one share it on the graphics card. */
	img: HTMLImageElement;
	/** x, y of each point in the picture, in its pixels. */
	points: ArrayLike<number>;
	/** Three point numbers each. */
	triangles: ArrayLike<number>;
}

export interface Layer {
	piece: Piece;
	/** x, y of each point in the view's units; without it, where the picture has it. */
	to?: ArrayLike<number> | undefined;
	/** 0 to 1, and 1 when left out. */
	alpha?: number;
	/**
	 * Smears the piece along the way it came: `to` at earlier times, one after
	 * another, the latest first. Needs `to`.
	 */
	trail?: ArrayLike<number> | undefined;
}

export interface Size {
	width: number;
	height: number;
}

/** What is shown of the plane the layers lie on; from 0, 0 when left out. */
export interface Area extends Size {
	x?: number;
	y?: number;
}

/** Pixels of the canvas, as WebGL counts them: from the bottom up. */
type Box = [left: number, bottom: number, width: number, height: number];

const VERTEX = `#version 300 es
uniform vec2 corner, size, picture;
in vec2 to, point;
out vec2 at;
void main() {
	at = point / picture;
	vec2 share = (to - corner) / size;
	gl_Position = vec4(share.x * 2. - 1., 1. - share.y * 2., 0, 1);
}`;

/** Numbers of the vertex shaders' inputs. */
const TO = 0;
const POINT = 1;
const FROM = 2;

// Drawn smaller than it is, a picture comes from a scaled copy; half a step
// towards the bigger one keeps it sharp.
const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D pixels;
uniform float alpha;
in vec2 at;
out vec4 color;
void main() { color = texture(pixels, at, -.5) * alpha; }`;

// Of a smeared piece many copies are added up, spread evenly over the way from
// one place of the trail to the next. Each copy lies in front of the one before
// it: so where a piece folds over itself, it counts only once for each copy.
const COPY_VERTEX = `#version 300 es
uniform vec2 corner, size, picture;
/** Of all copies: how many, the number of the first one here; how many here. */
uniform vec3 copies;
in vec2 to, point, from;
out vec2 at;
flat out float weight;
void main() {
	float number = copies.y + float(gl_InstanceID);
	float when = (number + .5) / copies.x * 2. - 1.;
	weight = exp(-4. * when * when);
	at = point / picture;
	vec2 place = mix(to, from, (float(gl_InstanceID) + .5) / copies.z);
	vec2 share = (place - corner) / size;
	gl_Position = vec4(share.x * 2. - 1., 1. - share.y * 2., 1. - 2. * (number + 1.) / (copies.x + 1.), 1);
}`;

const COPY_FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D pixels;
uniform float total;
in vec2 at;
flat in float weight;
out vec4 color;
void main() {
	color = texture(pixels, at, -.5);
	if (color.a == 0.) discard;
	color *= weight / total;
}`;

const SUM_VERTEX = `#version 300 es
void main() { gl_Position = vec4(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1, 0, 1); }`;

// Denser than the plain average, or the background shines through a fast piece.
const SUM_FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D sum;
uniform float alpha, dense;
out vec4 color;
void main() {
	color = texelFetch(sum, ivec2(gl_FragCoord), 0);
	if (color.a == 0.) discard;
	color *= (1. - pow(max(1. - color.a, 0.), dense)) / color.a * alpha;
}`;

/** px between two copies of a smeared piece where it is fastest; more leaves stripes. */
const COPY_PX = 1.25;
/** So many copies at most. */
const COPIES = 160;
/** From so many px on a smear is as dense as it gets, `DENSE`; 1 would be the plain average. */
const DENSE_PX = 12;
const DENSE = 4;

/** What the graphics card keeps of a piece. */
interface Kept {
	texture: WebGLTexture;
	points: WebGLBuffer;
	triangles: WebGLBuffer;
}

const floats = (numbers: ArrayLike<number>) =>
	numbers instanceof Float32Array ? numbers : new Float32Array(numbers);

interface Program<Name extends string> {
	program: WebGLProgram;
	at: Record<Name, WebGLUniformLocation | null>;
}

function programOf<Name extends string>(
	gl: WebGL2RenderingContext,
	vertex: string,
	fragment: string,
	uniforms: readonly Name[],
): Program<Name> {
	const program = gl.createProgram();
	for (const [type, source] of [
		[gl.VERTEX_SHADER, vertex],
		[gl.FRAGMENT_SHADER, fragment],
	] as const) {
		const shader = gl.createShader(type) as WebGLShader;
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		gl.attachShader(program, shader);
	}
	gl.bindAttribLocation(program, TO, "to");
	gl.bindAttribLocation(program, POINT, "point");
	gl.bindAttribLocation(program, FROM, "from");
	gl.linkProgram(program);
	// A context the browser took away answers null to everything.
	if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost())
		throw new Error(`WebGL: ${gl.getProgramInfoLog(program)}`);
	const at = Object.fromEntries(
		uniforms.map((name) => [name, gl.getUniformLocation(program, name)]),
	) as Program<Name>["at"];
	return { program, at };
}

/** What smeared layers need: a picture to add the copies up in, with more than 8 bits. */
interface Smear extends Size {
	copies: Program<"corner" | "size" | "picture" | "copies" | "total">;
	sum: Program<"alpha" | "dense">;
	picture: WebGLFramebuffer;
	color: WebGLTexture;
	depth: WebGLRenderbuffer;
}

class Painter {
	/** Gets the event `webglcontextlost` when the browser takes the context away. */
	readonly canvas: OffscreenCanvas;
	readonly #gl: WebGL2RenderingContext;
	readonly #kept = new Map<Piece, Kept>();
	/** The texture of each picture, and how many kept pieces use it. */
	readonly #textures = new Map<
		HTMLImageElement,
		{ texture: WebGLTexture; users: number }
	>();
	/** The points' places, anew for every layer drawn. */
	readonly #to: WebGLBuffer;
	readonly #sharp: Program<"corner" | "size" | "picture" | "alpha">;
	/** Made for the first smeared layer; null when the graphics card cannot add up. */
	#smear?: Smear | null;

	constructor(canvas: OffscreenCanvas, gl: WebGL2RenderingContext) {
		this.canvas = canvas;
		this.#gl = gl;
		this.#sharp = programOf(gl, VERTEX, FRAGMENT, ["corner", "size", "picture", "alpha"]);
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
		gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
		gl.enableVertexAttribArray(TO);
		gl.enableVertexAttribArray(POINT);
		this.#to = gl.createBuffer();
	}

	/** The browser took the context away: this painter draws nothing any more. */
	get lost() {
		return this.#gl.isContextLost();
	}

	/**
	 * `layers` from back to front on a picture of `size` pixels. The view is as
	 * big as fits, in the middle; what lies outside it is cut off.
	 */
	draw(size: Size, view: Area, layers: Iterable<Layer>): ImageBitmap {
		const { canvas } = this;
		const gl = this.#gl;
		if (canvas.width !== size.width) canvas.width = size.width;
		if (canvas.height !== size.height) canvas.height = size.height;
		const scale = Math.min(size.width / view.width, size.height / view.height);
		const width = view.width * scale;
		const height = view.height * scale;
		// The viewport takes whole pixels only, and cuts off what is outside.
		const shown: Box = [
			Math.round((size.width - width) / 2),
			Math.round((size.height - height) / 2),
			Math.round(width),
			Math.round(height),
		];
		gl.viewport(...shown);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.useProgram(this.#sharp.program);
		const { at } = this.#sharp;
		gl.uniform2f(at.corner, view.x ?? 0, view.y ?? 0);
		gl.uniform2f(at.size, view.width, view.height);
		for (const { piece, to, alpha = 1, trail } of layers) {
			if (to && trail?.length && this.#smeared(piece, to, trail, alpha, view, scale, shown)) {
				gl.useProgram(this.#sharp.program);
				continue;
			}
			const { naturalWidth, naturalHeight } = piece.img;
			gl.uniform2f(at.picture, naturalWidth, naturalHeight);
			gl.uniform1f(at.alpha, alpha);
			this.#bind(piece);
			if (to) {
				gl.bindBuffer(gl.ARRAY_BUFFER, this.#to);
				gl.bufferData(gl.ARRAY_BUFFER, floats(to), gl.DYNAMIC_DRAW);
			}
			gl.vertexAttribPointer(TO, 2, gl.FLOAT, false, 0, 0);
			gl.drawElements(
				gl.TRIANGLES,
				piece.triangles.length,
				gl.UNSIGNED_INT,
				0,
			);
		}
		return canvas.transferToImageBitmap();
	}

	/** The piece's texture, triangles and points on the picture. */
	#bind(piece: Piece) {
		const gl = this.#gl;
		const { texture, points, triangles } = this.#keep(piece);
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, triangles);
		gl.bindBuffer(gl.ARRAY_BUFFER, points);
		gl.vertexAttribPointer(POINT, 2, gl.FLOAT, false, 0, 0);
	}

	/** Draws a smeared piece; false when it hardly moves, or when it cannot. */
	#smeared(
		piece: Piece,
		to: ArrayLike<number>,
		trail: ArrayLike<number>,
		alpha: number,
		view: Area,
		scale: number,
		shown: Box,
	): boolean {
		const gl = this.#gl;
		const places = new Float32Array(to.length + trail.length);
		places.set(to);
		places.set(trail, to.length);
		const steps = Math.floor(trail.length / to.length);
		// How many copies each step of the trail needs, and how far all of it is.
		const counts: number[] = [];
		let way = 0;
		for (let step = 0; step < steps; step++) {
			let most = 0;
			for (let i = step * to.length; i < (step + 1) * to.length; i += 2)
				most = Math.max(
					most,
					Math.hypot(
						(places[i] as number) - (places[i + to.length] as number),
						(places[i + 1] as number) - (places[i + to.length + 1] as number),
					),
				);
			way += most * scale;
			counts.push(most * scale);
		}
		if (way < 0.5) return false;
		const smear = this.#smearing();
		if (!smear) return false;
		// The same number for each step: the steps are equally long in time.
		const each = Math.ceil(
			Math.min(COPIES / steps, Math.max(1, Math.max(...counts) / COPY_PX)),
		);
		const all = each * steps;

		const box = this.#box(places, view, shown);
		if (!box) return true;
		gl.enable(gl.SCISSOR_TEST);
		gl.scissor(...box);

		gl.bindFramebuffer(gl.FRAMEBUFFER, smear.picture);
		gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
		gl.enable(gl.DEPTH_TEST);
		gl.blendFunc(gl.ONE, gl.ONE);
		const { at } = smear.copies;
		gl.useProgram(smear.copies.program);
		gl.uniform2f(at.corner, view.x ?? 0, view.y ?? 0);
		gl.uniform2f(at.size, view.width, view.height);
		gl.uniform2f(at.picture, piece.img.naturalWidth, piece.img.naturalHeight);
		let total = 0;
		for (let i = 0; i < all; i++)
			total += Math.exp(-4 * (((i + 0.5) / all) * 2 - 1) ** 2);
		gl.uniform1f(at.total, total);
		this.#bind(piece);
		gl.bindBuffer(gl.ARRAY_BUFFER, this.#to);
		gl.bufferData(gl.ARRAY_BUFFER, places, gl.DYNAMIC_DRAW);
		gl.enableVertexAttribArray(FROM);
		for (let step = 0; step < steps; step++) {
			gl.vertexAttribPointer(TO, 2, gl.FLOAT, false, 0, step * to.length * 4);
			gl.vertexAttribPointer(
				FROM,
				2,
				gl.FLOAT,
				false,
				0,
				(step + 1) * to.length * 4,
			);
			gl.uniform3f(at.copies, all, step * each, each);
			gl.drawElementsInstanced(
				gl.TRIANGLES,
				piece.triangles.length,
				gl.UNSIGNED_INT,
				0,
				each,
			);
		}
		gl.disableVertexAttribArray(FROM);
		gl.disable(gl.DEPTH_TEST);

		gl.bindFramebuffer(gl.FRAMEBUFFER, null);
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
		gl.useProgram(smear.sum.program);
		gl.uniform1f(smear.sum.at.alpha, alpha);
		gl.uniform1f(
			smear.sum.at.dense,
			1 + (DENSE - 1) * Math.min(1, way / DENSE_PX),
		);
		gl.bindTexture(gl.TEXTURE_2D, smear.color);
		gl.disableVertexAttribArray(TO);
		gl.disableVertexAttribArray(POINT);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		gl.enableVertexAttribArray(TO);
		gl.enableVertexAttribArray(POINT);
		gl.disable(gl.SCISSOR_TEST);
		return true;
	}

	/** The pixels around these places; undefined when none is shown. `shown`: those of the view. */
	#box(
		places: Float32Array,
		view: Area,
		[left, bottom, width, height]: Box,
	): Box | undefined {
		let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
		for (let i = 0; i < places.length; i += 2) {
			const [x, y] = [places[i] as number, places[i + 1] as number];
			x0 = Math.min(x0, x);
			x1 = Math.max(x1, x);
			y0 = Math.min(y0, y);
			y1 = Math.max(y1, y);
		}
		const { x = 0, y = 0 } = view;
		const pixel = (share: number, from: number, size: number) =>
			from + Math.min(1, Math.max(0, share)) * size;
		const px0 = Math.floor(pixel((x0 - x) / view.width, left, width));
		const px1 = Math.ceil(pixel((x1 - x) / view.width, left, width));
		const py0 = Math.floor(pixel(1 - (y1 - y) / view.height, bottom, height));
		const py1 = Math.ceil(pixel(1 - (y0 - y) / view.height, bottom, height));
		return px1 > px0 && py1 > py0
			? [px0, py0, px1 - px0, py1 - py0]
			: undefined;
	}

	/** What smeared layers need, as big as the canvas. */
	#smearing(): Smear | null {
		const gl = this.#gl;
		const { width, height } = this.canvas;
		if (this.#smear === undefined)
			this.#smear = gl.getExtension("EXT_color_buffer_float")
				? {
						width: 0,
						height: 0,
						copies: programOf(gl, COPY_VERTEX, COPY_FRAGMENT, [
							"corner",
							"size",
							"picture",
							"copies",
							"total",
						]),
						sum: programOf(gl, SUM_VERTEX, SUM_FRAGMENT, ["alpha", "dense"]),
						picture: gl.createFramebuffer(),
						color: gl.createTexture(),
						depth: gl.createRenderbuffer(),
					}
				: null;
		const smear = this.#smear;
		if (!smear || (smear.width === width && smear.height === height))
			return smear;
		Object.assign(smear, { width, height });
		gl.bindTexture(gl.TEXTURE_2D, smear.color);
		gl.texImage2D(
			gl.TEXTURE_2D,
			0,
			gl.RGBA16F,
			width,
			height,
			0,
			gl.RGBA,
			gl.HALF_FLOAT,
			null,
		);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
		gl.bindRenderbuffer(gl.RENDERBUFFER, smear.depth);
		gl.renderbufferStorage(
			gl.RENDERBUFFER,
			gl.DEPTH_COMPONENT16,
			width,
			height,
		);
		gl.bindFramebuffer(gl.FRAMEBUFFER, smear.picture);
		gl.framebufferTexture2D(
			gl.FRAMEBUFFER,
			gl.COLOR_ATTACHMENT0,
			gl.TEXTURE_2D,
			smear.color,
			0,
		);
		gl.framebufferRenderbuffer(
			gl.FRAMEBUFFER,
			gl.DEPTH_ATTACHMENT,
			gl.RENDERBUFFER,
			smear.depth,
		);
		gl.bindFramebuffer(gl.FRAMEBUFFER, null);
		return smear;
	}

	/** Drops what it keeps of these pieces; drawn again, they are loaded again. */
	free(pieces: Iterable<Piece>) {
		const gl = this.#gl;
		for (const piece of pieces) {
			const kept = this.#kept.get(piece);
			if (!kept) continue;
			this.#kept.delete(piece);
			gl.deleteBuffer(kept.points);
			gl.deleteBuffer(kept.triangles);
			const shared = this.#textures.get(piece.img);
			if (!shared || --shared.users) continue;
			this.#textures.delete(piece.img);
			gl.deleteTexture(shared.texture);
		}
	}

	#keep(piece: Piece): Kept {
		const old = this.#kept.get(piece);
		if (old) return old;
		const gl = this.#gl;
		const kept: Kept = {
			texture: this.#texture(piece.img),
			points: gl.createBuffer(),
			triangles: gl.createBuffer(),
		};
		this.#kept.set(piece, kept);
		gl.bindBuffer(gl.ARRAY_BUFFER, kept.points);
		gl.bufferData(gl.ARRAY_BUFFER, floats(piece.points), gl.STATIC_DRAW);
		gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, kept.triangles);
		gl.bufferData(
			gl.ELEMENT_ARRAY_BUFFER,
			new Uint32Array(piece.triangles),
			gl.STATIC_DRAW,
		);
		return kept;
	}

	/** The texture of a picture, for one more piece. */
	#texture(img: HTMLImageElement): WebGLTexture {
		const known = this.#textures.get(img);
		if (known) {
			known.users++;
			return known.texture;
		}
		const gl = this.#gl;
		const texture = gl.createTexture();
		this.#textures.set(img, { texture, users: 1 });
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
		gl.generateMipmap(gl.TEXTURE_2D);
		for (const [name, value] of [
			[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR],
			[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
			[gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
		] as const)
			gl.texParameteri(gl.TEXTURE_2D, name, value);
		return texture;
	}
}

export type { Painter };

let current: Painter | undefined;

/**
 * The page's painter; a new one when the browser took the WebGL context away.
 * Undefined while there is no WebGL 2.
 */
export function painter(): Painter | undefined {
	if (current && !current.lost) return current;
	current = undefined;
	const canvas = new OffscreenCanvas(1, 1);
	const gl = canvas.getContext("webgl2");
	if (gl && !gl.isContextLost()) current = new Painter(canvas, gl);
	return current;
}
