/** The demo page: a dummy walks or runs along the ground. AGENTS.md says what tests may count on. */

import {
	load,
	Player,
	type Pose,
	type Puppet,
	type Sources,
	type View,
} from "./piying.js";

declare global {
	interface Window {
		demo: { player?: Player; puppet?: Puppet };
	}
}

const FRAME_MS = 1000 / 24;
const SLOW = 0.25;
/** Room for the bigger dummy and the ground below it. */
const VIEW: View = { x: -280, y: -470, width: 560, height: 520 };

const byId = <T extends HTMLElement>(id: string) =>
	document.getElementById(id) as T;
const play = byId<HTMLButtonElement>("play");
const slow = byId<HTMLButtonElement>("slow");
const next = byId<HTMLButtonElement>("next");
const showBones = byId<HTMLInputElement>("show-bones");
const blur = byId<HTMLInputElement>("blur");
const dummy = byId<HTMLSelectElement>("dummy");
const motionFile = byId<HTMLSelectElement>("motion-file");
const error = byId("error");
const time = byId<HTMLOutputElement>("time");
const character = byId<HTMLTextAreaElement>("character");
const motion = byId<HTMLTextAreaElement>("motion");
const puppetCanvas = byId<HTMLCanvasElement>("puppet");
const groundCanvas = byId<HTMLCanvasElement>("ground");
const bonesCanvas = byId<HTMLCanvasElement>("bones");

window.demo = {};
const isSlow = () => slow.ariaPressed === "true";

// ---------------------------------------------------------------- drawing

/** An empty canvas that shows the same as the puppet's, in px of the character. */
function sheet(canvas: HTMLCanvasElement, view: View) {
	const { width, height } = puppetCanvas;
	canvas.width = width; // empties it
	canvas.height = height;
	const c = canvas.getContext("2d") as CanvasRenderingContext2D;
	const scale = width / view.width;
	c.setTransform(scale, 0, 0, scale, -view.x * scale, -view.y * scale);
	const { color } = getComputedStyle(canvas);
	c.strokeStyle = color;
	c.fillStyle = color;
	return c;
}

/** The ground with a mark every 20 px, a long one with its number every 100. */
function drawGround(view: View) {
	const c = sheet(groundCanvas, view);
	const end = view.x + view.width;
	c.lineWidth = 2;
	c.beginPath();
	c.moveTo(view.x, 1);
	c.lineTo(end, 1);
	c.font = "13px system-ui, sans-serif";
	c.textAlign = "center";
	for (let n = Math.ceil(view.x / 20) - 2; n * 20 < end + 40; n++) {
		const long = n % 5 === 0;
		c.moveTo(n * 20, 1);
		c.lineTo(n * 20, long ? 16 : 8);
		if (long) c.fillText(String(n * 20), n * 20, 31);
	}
	c.stroke();
}

/** A line from the joint of each bone to that of the bone it hangs on. */
function drawBones({ root, joints }: Pose, view: View, puppet: Puppet) {
	if (!showBones.checked) {
		bonesCanvas.width = 0;
		return;
	}
	const c = sheet(bonesCanvas, view);
	c.translate(...root);
	c.lineWidth = 2.5;
	const { bones } = puppet.character.skeleton;
	const at = (i: number) => [joints[2 * i], joints[2 * i + 1]] as const;
	bones.forEach(({ parent }, i) => {
		c.beginPath();
		c.arc(...at(i), 4.5, 0, 2 * Math.PI);
		c.fill();
		if (parent === undefined) return;
		c.beginPath();
		c.moveTo(...at(i));
		c.lineTo(...at(bones.findIndex(({ name }) => name === parent)));
		c.stroke();
	});
}

// ----------------------------------------------------------------- showing

/** What the buttons say; also after a motion that plays once has ended. */
function showState() {
	const { player, puppet } = window.demo;
	for (const button of [play, slow, next]) button.disabled = !player;
	play.textContent = player && !player.paused ? "暫停" : "播放";
	if (!player || !puppet) {
		time.value = "";
		return;
	}
	const { ms, loop } = puppet.motion.motion;
	const passed = loop ? player.time % ms : Math.min(player.time, ms);
	// A little more, so that whole frames are not rounded down.
	const frame = Math.floor(passed / FRAME_MS + 1e-6) + 1;
	time.value = `第 ${frame} 格，${passed.toFixed(0)} / ${ms} ms`;
}

function clear() {
	window.demo.player?.destroy();
	window.demo = {};
	for (const canvas of [groundCanvas, bonesCanvas]) canvas.width = 0;
	showState();
}

/** Counts what was asked for: only the last one is shown, however long the others take. */
let asked = 0;

async function show(sources: Sources) {
	const mine = ++asked;
	error.hidden = true;
	try {
		const puppet = await load(sources);
		if (mine !== asked) return;
		clear();
		const player = new Player(puppet, puppetCanvas, {
			view: VIEW,
			follow: true,
			ondraw(pose, view) {
				drawGround(view);
				drawBones(pose, view, puppet);
				showState();
			},
		});
		window.demo = { player, puppet };
		player.speed = isSlow() ? SLOW : 1;
		player.blur = blur.checked;
		player.play();
		showState();
	} catch (e) {
		if (mine !== asked) return;
		clear();
		error.textContent = e instanceof Error ? e.message : String(e);
		error.hidden = false;
	}
}

// ---------------------------------------------------------------- controls

const query = new URLSearchParams(location.search);
let motionUrl = query.get("motion") ?? motionFile.value;
let characterUrl = query.get("character") ?? dummy.value;
// Another character or motion than the two: neither is chosen.
motionFile.value = motionUrl;
dummy.value = characterUrl;

async function showFiles() {
	const urls = [characterUrl, motionUrl] as const;
	const shown = show({ character: { url: urls[0] }, motion: { url: urls[1] } });
	await Promise.all(
		[character, motion].map(async (box, i) => {
			const response = await fetch(urls[i]);
			const text = response.ok ? await response.text() : "";
			if (urls[0] === characterUrl && urls[1] === motionUrl) box.value = text;
		}),
	);
	await shown;
}

play.onclick = () => {
	const { player } = window.demo;
	if (player?.paused) player.play();
	else player?.pause();
	showState();
};
slow.onclick = () => {
	slow.ariaPressed = String(!isSlow());
	const { player } = window.demo;
	if (player) player.speed = isSlow() ? SLOW : 1;
};
next.onclick = () => window.demo.player?.step(FRAME_MS);
showBones.onchange = () => {
	const { player } = window.demo;
	if (player) player.time += 0; // draws again
};
blur.onchange = () => {
	const { player } = window.demo;
	if (player) player.blur = blur.checked;
};
dummy.onchange = () => {
	characterUrl = dummy.value;
	showFiles();
};
motionFile.onchange = () => {
	motionUrl = motionFile.value;
	showFiles();
};
byId<HTMLFormElement>("texts").onsubmit = (e) => {
	e.preventDefault();
	show({
		character: { text: character.value },
		motion: { text: motion.value },
		pictures: characterUrl,
	});
};

showFiles();
