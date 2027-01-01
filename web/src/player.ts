import { Drawing, type View } from "./drawing.js";
import type { Puppet } from "./load.js";
import type { Pose } from "./wasm.js";

export interface PlayerOptions {
	/** What the canvas shows, as big as fits, in the middle. */
	view: View;
	/** The view goes along with the x of the pose's `root`. */
	follow?: boolean;
	/** After each picture. `view` is what the whole canvas shows. */
	ondraw?(pose: Pose, view: View): void;
}

/** A longer time between two pictures means that nobody saw them: a hidden tab, a machine asleep. */
const GAP_MS = 1000;

/** Plays a puppet on a canvas: keeps the time and draws. */
export class Player {
	/** 1 = as the motion says, 0.5 = half as fast. */
	speed = 1;
	readonly #puppet: Puppet;
	readonly #options: PlayerOptions;
	readonly #canvas: HTMLCanvasElement;
	readonly #listeners = new AbortController();
	readonly #sizes = new ResizeObserver(() => this.#draw());
	#drawing: Drawing;
	#time = 0;
	/** The request for the next picture; undefined while it is paused. */
	#frame?: number;
	/** When the picture before was drawn. */
	#last?: number;

	constructor(
		puppet: Puppet,
		canvas: HTMLCanvasElement,
		options: PlayerOptions,
	) {
		const gl = canvas.getContext("webgl2");
		if (!gl) throw new Error("this browser has no WebGL 2");
		this.#puppet = puppet;
		this.#canvas = canvas;
		this.#options = options;
		this.#drawing = new Drawing(gl, puppet);
		const { signal } = this.#listeners;
		// The browser may take the graphics card away and give it back, empty.
		canvas.addEventListener("webglcontextlost", (e) => e.preventDefault(), {
			signal,
		});
		canvas.addEventListener(
			"webglcontextrestored",
			() => {
				this.#drawing = new Drawing(gl, puppet);
				this.#draw();
			},
			{ signal },
		);
		this.#draw();
		this.#sizes.observe(canvas);
	}

	get paused() {
		return this.#frame === undefined;
	}

	/** Goes on, from the start again when the motion is over. */
	play() {
		if (!this.paused || this.#listeners.signal.aborted) return;
		if (this.#over) this.#time = 0;
		this.#last = undefined;
		this.#frame = requestAnimationFrame(this.#tick);
	}

	pause() {
		if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
		this.#frame = undefined;
	}

	/** ms since the start of the motion, over all rounds. */
	get time() {
		return this.#time;
	}

	set time(ms: number) {
		this.#time = ms;
		this.#draw();
	}

	/** Pauses, and goes on by `ms`. */
	step(ms: number) {
		this.pause();
		this.time += ms;
	}

	/** Stops for good, empties the canvas and frees what it keeps on the graphics card. */
	destroy() {
		if (this.#listeners.signal.aborted) return;
		this.pause();
		this.#listeners.abort();
		this.#sizes.disconnect();
		this.#drawing.destroy();
	}

	/** Whether a motion that plays once is at its end. */
	get #over() {
		const { loop, ms } = this.#puppet.motion.motion;
		return !loop && this.#time >= ms;
	}

	#tick = (now: number) => {
		const passed = now - (this.#last ?? now);
		this.#last = now;
		if (passed < GAP_MS) this.#time += passed * this.speed;
		this.#frame = this.#over ? undefined : requestAnimationFrame(this.#tick);
		this.#draw();
	};

	#draw() {
		const canvas = this.#canvas;
		const { clientWidth, clientHeight } = canvas;
		const width = Math.round(clientWidth * devicePixelRatio);
		const height = Math.round(clientHeight * devicePixelRatio);
		if (!width || !height || this.#listeners.signal.aborted) return;
		// Setting the size empties it, even to the same.
		if (canvas.width !== width) canvas.width = width;
		if (canvas.height !== height) canvas.height = height;
		// Without a size from CSS that made the canvas itself bigger, and the next
		// picture would again: keep the width it had, and the height with it. (Only
		// one of them changes when CSS gives the other: that is rounding.)
		if (
			canvas.clientWidth !== clientWidth &&
			canvas.clientHeight !== clientHeight
		)
			canvas.style.width = `${clientWidth}px`;
		const pose = this.#puppet.pose(this.#time);
		const { view, follow, ondraw } = this.#options;
		const scale = Math.min(width / view.width, height / view.height);
		const whole = { width: width / scale, height: height / scale };
		const shown = {
			x: view.x - (whole.width - view.width) / 2 + (follow ? pose.root[0] : 0),
			y: view.y - (whole.height - view.height) / 2,
			...whole,
		};
		this.#drawing.draw(pose, shown);
		ondraw?.(pose, shown);
	}
}
