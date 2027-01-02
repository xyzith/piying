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
	to?: ArrayLike<number>;
	/** 0 to 1, and 1 when left out. */
	alpha?: number;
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

const VERTEX = `#version 300 es
uniform vec2 corner, size, picture;
in vec2 to, point;
out vec2 at;
void main() {
	at = point / picture;
	vec2 share = (to - corner) / size;
	gl_Position = vec4(share.x * 2. - 1., 1. - share.y * 2., 0, 1);
}`;

/** Numbers of the vertex shader's inputs. */
const TO = 0;
const POINT = 1;

// Drawn smaller than it is, a picture comes from a scaled copy; half a step
// towards the bigger one keeps it sharp.
const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D pixels;
uniform float alpha;
in vec2 at;
out vec4 color;
void main() { color = texture(pixels, at, -.5) * alpha; }`;

/** What the graphics card keeps of a piece. */
interface Kept {
	texture: WebGLTexture;
	points: WebGLBuffer;
	triangles: WebGLBuffer;
}

const floats = (numbers: ArrayLike<number>) =>
	numbers instanceof Float32Array ? numbers : new Float32Array(numbers);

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
	readonly #uniform: Record<
		"corner" | "size" | "picture" | "alpha",
		WebGLUniformLocation | null
	>;

	constructor(canvas: OffscreenCanvas, gl: WebGL2RenderingContext) {
		this.canvas = canvas;
		this.#gl = gl;
		const program = gl.createProgram();
		for (const [type, source] of [
			[gl.VERTEX_SHADER, VERTEX],
			[gl.FRAGMENT_SHADER, FRAGMENT],
		] as const) {
			const shader = gl.createShader(type) as WebGLShader;
			gl.shaderSource(shader, source);
			gl.compileShader(shader);
			gl.attachShader(program, shader);
		}
		gl.bindAttribLocation(program, TO, "to");
		gl.bindAttribLocation(program, POINT, "point");
		gl.linkProgram(program);
		// A context the browser took away answers null to everything.
		if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost())
			throw new Error(`WebGL: ${gl.getProgramInfoLog(program)}`);
		gl.useProgram(program);
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
		gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
		gl.enableVertexAttribArray(TO);
		gl.enableVertexAttribArray(POINT);
		this.#to = gl.createBuffer();
		this.#uniform = {
			corner: gl.getUniformLocation(program, "corner"),
			size: gl.getUniformLocation(program, "size"),
			picture: gl.getUniformLocation(program, "picture"),
			alpha: gl.getUniformLocation(program, "alpha"),
		};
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
		gl.viewport(
			Math.round((size.width - width) / 2),
			Math.round((size.height - height) / 2),
			Math.round(width),
			Math.round(height),
		);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.uniform2f(this.#uniform.corner, view.x ?? 0, view.y ?? 0);
		gl.uniform2f(this.#uniform.size, view.width, view.height);
		for (const { piece, to, alpha = 1 } of layers) {
			const { texture, points, triangles } = this.#keep(piece);
			const { naturalWidth, naturalHeight } = piece.img;
			gl.uniform2f(this.#uniform.picture, naturalWidth, naturalHeight);
			gl.uniform1f(this.#uniform.alpha, alpha);
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.bindBuffer(gl.ARRAY_BUFFER, points);
			gl.vertexAttribPointer(POINT, 2, gl.FLOAT, false, 0, 0);
			if (to) {
				gl.bindBuffer(gl.ARRAY_BUFFER, this.#to);
				gl.bufferData(gl.ARRAY_BUFFER, floats(to), gl.DYNAMIC_DRAW);
			}
			gl.vertexAttribPointer(TO, 2, gl.FLOAT, false, 0, 0);
			gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, triangles);
			gl.drawElements(
				gl.TRIANGLES,
				piece.triangles.length,
				gl.UNSIGNED_INT,
				0,
			);
		}
		return canvas.transferToImageBitmap();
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
		])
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
