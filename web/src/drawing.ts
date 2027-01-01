import type { Puppet } from "./load.js";
import type { Pose } from "./wasm.js";

/** A rectangle in px of the character. */
export interface View {
	x: number;
	y: number;
	width: number;
	height: number;
}

const VERTEX = `#version 300 es
uniform vec2 corner, size;
in vec2 place, point;
out vec2 at;
void main() {
	at = point;
	vec2 share = (place - corner) / size;
	gl_Position = vec4(share.x * 2. - 1., 1. - share.y * 2., 0, 1);
}`;

// Drawn smaller than it is, a picture comes from a scaled copy; half a step
// towards the bigger one keeps it sharp.
const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D pixels;
in vec2 at;
out vec4 color;
void main() { color = texture(pixels, at, -.5); }`;

/** Draws one puppet with WebGL: what it needs for that on the graphics card. */
export class Drawing {
	readonly #gl: WebGL2RenderingContext;
	readonly #program: WebGLProgram;
	readonly #textures = new Map<HTMLImageElement, WebGLTexture>();
	readonly #buffers: WebGLBuffer[] = [];
	readonly #places: WebGLBuffer;
	readonly #corner: WebGLUniformLocation | null;
	readonly #size: WebGLUniformLocation | null;
	/** For each part, the texture of its picture and where its triangles are. */
	readonly #parts: { texture: WebGLTexture; from: number; count: number }[] =
		[];

	constructor(gl: WebGL2RenderingContext, { character, images }: Puppet) {
		this.#gl = gl;
		const program = gl.createProgram();
		this.#program = program;
		for (const [type, source] of [
			[gl.VERTEX_SHADER, VERTEX],
			[gl.FRAGMENT_SHADER, FRAGMENT],
		] as const) {
			const shader = gl.createShader(type) as WebGLShader;
			gl.shaderSource(shader, source);
			gl.compileShader(shader);
			gl.attachShader(program, shader);
			gl.deleteShader(shader); // goes with the program
		}
		gl.linkProgram(program);
		// A context the browser took away answers null to everything.
		if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost())
			throw new Error(`WebGL: ${gl.getProgramInfoLog(program)}`);
		gl.useProgram(program);
		this.#corner = gl.getUniformLocation(program, "corner");
		this.#size = gl.getUniformLocation(program, "size");
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

		// All parts are in the same buffers, one after another.
		const points: number[] = [];
		const triangles: number[] = [];
		character.parts.forEach((part, i) => {
			const image = images[i];
			const first = points.length / 2;
			const { naturalWidth, naturalHeight } = image;
			for (let p = 0; p < part.points.length; p += 2)
				points.push(
					part.points[p] / naturalWidth,
					part.points[p + 1] / naturalHeight,
				);
			this.#parts.push({
				texture: this.#texture(image),
				from: triangles.length * Uint32Array.BYTES_PER_ELEMENT,
				count: part.triangles.length,
			});
			for (const corner of part.triangles) triangles.push(first + corner);
		});
		this.#places = this.#attribute("place");
		this.#attribute("point");
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(points), gl.STATIC_DRAW);
		gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.#buffer());
		gl.bufferData(
			gl.ELEMENT_ARRAY_BUFFER,
			new Uint32Array(triangles),
			gl.STATIC_DRAW,
		);
	}

	/** Draws the pose so that `view` fills the canvas. */
	draw({ root, points, order }: Pose, view: View) {
		const gl = this.#gl;
		gl.viewport(0, 0, gl.canvas.width, gl.canvas.height);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.uniform2f(this.#corner, view.x - root[0], view.y - root[1]);
		gl.uniform2f(this.#size, view.width, view.height);
		gl.bindBuffer(gl.ARRAY_BUFFER, this.#places);
		gl.bufferData(gl.ARRAY_BUFFER, points, gl.DYNAMIC_DRAW);
		for (const part of order) {
			const { texture, from, count } = this.#parts[part];
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, from);
		}
	}

	/** Empties the canvas and frees everything. */
	destroy() {
		const gl = this.#gl;
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.deleteProgram(this.#program);
		for (const buffer of this.#buffers) gl.deleteBuffer(buffer);
		for (const texture of this.#textures.values()) gl.deleteTexture(texture);
	}

	#buffer(): WebGLBuffer {
		const buffer = this.#gl.createBuffer();
		this.#buffers.push(buffer);
		return buffer;
	}

	/** A buffer with two numbers for each point. */
	#attribute(name: string): WebGLBuffer {
		const gl = this.#gl;
		const buffer = this.#buffer();
		const at = gl.getAttribLocation(this.#program, name);
		gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
		// A lost context says -1 for every name.
		if (at >= 0) {
			gl.enableVertexAttribArray(at);
			gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
		}
		return buffer;
	}

	/** The texture of a picture; parts with the same picture share it. */
	#texture(image: HTMLImageElement): WebGLTexture {
		const known = this.#textures.get(image);
		if (known) return known;
		const gl = this.#gl;
		const texture = gl.createTexture();
		this.#textures.set(image, texture);
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
		gl.texImage2D(
			gl.TEXTURE_2D,
			0,
			gl.RGBA,
			gl.RGBA,
			gl.UNSIGNED_BYTE,
			image,
		);
		gl.generateMipmap(gl.TEXTURE_2D);
		gl.texParameteri(
			gl.TEXTURE_2D,
			gl.TEXTURE_MIN_FILTER,
			gl.LINEAR_MIPMAP_LINEAR,
		);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
		return texture;
	}
}
