// Makes the dummies and their walk: node web/demo/make-dummy.mjs FOLDER
// Everything the demo shows comes from the numbers here: two characters of plain
// shapes and one walk for both. The walk starts from the feet; the angles of the
// legs follow from where the foot has to be. The player only gets the angles.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";

const out = process.argv[2];
const round = (v, places = 2) => Number(v.toFixed(places));
const write = (path, json) => writeFileSync(join(out, path), JSON.stringify(json));

// Legs, in shares of their length from the hip to the ground (the `unit`). Both
// dummies have the same, so that the feet of the same walk stay on the ground.
const LEG = {
	thigh: 0.46,
	shin: 0.44,
	ankle: 0.1, // above the ground
	// The sole from the ankle: back end, ball, tip. The tip is a little off the ground.
	heel: [-0.1, 0.1],
	ball: [0.14, 0.1],
	tip: [0.23, 0.06],
};

// ---------------------------------------------------------------- pictures

/** A PNG of one colour; `inside(x, y)` says what is filled. */
function png(width, height, color, inside) {
	const FINE = 4; // looks at FINE × FINE places in each pixel, for smooth edges
	const rows = Buffer.alloc((width * 4 + 1) * height);
	for (let y = 0; y < height; y++)
		for (let x = 0; x < width; x++) {
			let hits = 0;
			for (let i = 0; i < FINE * FINE; i++) {
				const u = x + ((i % FINE) + 0.5) / FINE;
				const v = y + (Math.floor(i / FINE) + 0.5) / FINE;
				if (inside(u, v)) hits++;
			}
			const alpha = Math.round((hits / FINE ** 2) * 255);
			rows.set([...color, alpha], y * (width * 4 + 1) + 1 + x * 4);
		}
	const chunk = (type, data) => {
		const body = Buffer.concat([Buffer.from(type), data]);
		const whole = Buffer.alloc(body.length + 8);
		whole.writeUInt32BE(data.length);
		body.copy(whole, 4);
		whole.writeUInt32BE(crc32(body), body.length + 4);
		return whole;
	};
	const head = Buffer.alloc(13);
	head.writeUInt32BE(width);
	head.writeUInt32BE(height, 4);
	head.set([8, 6], 8); // 8 bits each of red, green, blue, alpha
	return Buffer.concat([
		Buffer.from("\x89PNG\r\n\x1a\n", "latin1"),
		chunk("IHDR", head),
		chunk("IDAT", deflateSync(rows)),
		chunk("IEND", Buffer.alloc(0)),
	]);
}

/** Round at both ends and as wide as given: r0 around [x, y0], r1 around [x, y1]. */
const limb = (x, y0, r0, y1, r1) => (u, v) => {
	const along = Math.min(Math.max((v - y0) / (y1 - y0), 0), 1);
	const r = r0 + (r1 - r0) * along;
	return Math.hypot(u - x, v - y0 - (y1 - y0) * along) <= r;
};

/** Inside a polygon whose corners go round one way, none of them inwards. */
const polygon = (corners) => (u, v) =>
	corners.every(([x, y], i) => {
		const [x1, y1] = corners[(i + 1) % corners.length];
		return (x1 - x) * (v - y) - (y1 - y) * (u - x) >= 0;
	});

// ------------------------------------------------------------------ meshes

/** Two points for each y, left and right, as a strip. */
function strip(width, ys) {
	const points = ys.flatMap((y) => [0, round(y), width, round(y)]);
	const triangles = ys
		.slice(1)
		.flatMap((_, i) => [0, 1, 2, 1, 3, 2].map((corner) => 2 * i + corner));
	return { points, triangles };
}

/** A strip with a row every 2 px where it bends. */
function bendStrip(width, height, knee, bend) {
	const ys = [0];
	const rows = Math.ceil(bend / 2);
	for (let i = 0; i <= rows; i++) ys.push(knee + bend * (i / rows - 0.5));
	return strip(width, [...ys, height]);
}

/** A polygon without corners inwards, as a fan around its first corner. */
function fan(corners) {
	const points = corners.flat().map((v) => round(v));
	const triangles = corners.slice(2).flatMap((_, i) => [0, i + 1, i + 2]);
	return { points, triangles };
}

// -------------------------------------------------------------- characters

const shade = (color, share) => color.map((v) => Math.round(v * share));
const FAR = 0.68;

/** `size` in px: the leg, and everything that may differ between characters. */
function makeDummy(folder, size) {
	mkdirSync(join(out, folder), { recursive: true });
	const pictures = {};
	const draw = (name, ...picture) => {
		pictures[name] = `${name}.png`;
		writeFileSync(join(out, folder, `${name}.png`), png(...picture));
	};
	/** The near and the far one: the same shape, the far one darker. */
	const drawBoth = (name, width, height, color, inside) => {
		draw(`${name}_near`, width, height, color, inside);
		draw(`${name}_far`, width, height, shade(color, FAR), inside);
	};
	const { leg: unit, torso, arm, head, colors } = size;
	const px = (share) => round(share * unit);

	// A limb that bends: its picture is 1 px wider than it on each side.
	const limbPart = (name, upper, lower, radius, endRadius, color) => {
		const x = Math.ceil(radius) + 1;
		const y = x;
		const length = upper + lower;
		const width = 2 * x;
		const height = Math.ceil(y + length + endRadius) + 1;
		drawBoth(name, width, height, color, limb(x, y, radius, y + length, endRadius));
		// Wider than the limb is there, so that the inner side does not fold.
		const bend = round(2.6 * radius);
		return { joint: [x, y], bend, ...bendStrip(width, height, y + upper, bend) };
	};
	const leg = limbPart("leg", px(LEG.thigh), px(LEG.shin), 0.095 * unit, 0.055 * unit, colors.legs);
	const armPart = limbPart("arm", arm.upper, arm.lower, arm.radius, arm.radius * 0.8, colors.arms);

	// The shoe. Its mesh is its outline: the lowest points are those of the sole.
	const ankle = [-LEG.heel[0], LEG.ankle * 0.9];
	const corners = [
		[-0.055, -LEG.ankle * 0.5],
		[0.055, -LEG.ankle * 0.5],
		[0.17, 0.0],
		LEG.tip,
		LEG.ball,
		LEG.heel,
		[LEG.heel[0], 0.02],
	].map(([x, y]) => [px(x + ankle[0]), px(y + ankle[1])]);
	const wide = Math.ceil(px(LEG.tip[0] + ankle[0]));
	const high = Math.ceil(px(LEG.ankle + ankle[1]));
	// The colour goes on past the outline, which the mesh cuts out.
	drawBoth("shoe", wide, high, colors.legs, () => true);
	const shoe = { joint: ankle.map(px), ...fan(corners) };

	const torsoX = Math.ceil(torso.chest) + 1;
	const torsoWidth = 2 * torsoX;
	const torsoHeight = Math.ceil(torso.chest + torso.length + torso.hips) + 2;
	const shoulder = torsoX; // the middle of the round top
	draw("torso", torsoWidth, torsoHeight, colors.torso,
		limb(torsoX, shoulder, torso.chest, shoulder + torso.length, torso.hips));

	// The head with its neck, and a nose, to see where it looks.
	const r = head.radius;
	const headWidth = Math.ceil(2.5 * r);
	const headHeight = Math.ceil(2 * r + head.neck + 2);
	const [cx, cy] = [r + 1, r + 1];
	const neck = limb(cx, cy, r * 0.42, headHeight - r * 0.42 - 1, r * 0.42);
	const nose = polygon([[cx + 0.8 * r, cy - 0.35 * r], [cx + 1.35 * r, cy + 0.2 * r], [cx + 0.8 * r, cy + 0.35 * r]]);
	draw("head", headWidth, headHeight, colors.head, (u, v) =>
		Math.hypot(u - cx, v - cy) <= r || neck(u, v) || nose(u, v));

	const shoulderAt = [0, -torso.length];
	const side = (where) => [
		{ name: `arm_${where}`, parent: "torso", at: shoulderAt },
		{ name: `forearm_${where}`, parent: `arm_${where}`, at: [0, arm.upper] },
		{ name: `hand_${where}`, parent: `forearm_${where}`, at: [0, arm.lower] },
		{ name: `thigh_${where}`, parent: "pelvis", at: [0, 0] },
		{ name: `shin_${where}`, parent: `thigh_${where}`, at: [0, px(LEG.thigh)] },
		{ name: `foot_${where}`, parent: `shin_${where}`, at: [0, px(LEG.shin)] },
		{ name: `toe_${where}`, parent: `foot_${where}`, at: LEG.ball.map(px) },
	];
	const limbs = (where) => ({
		arm: { name: `arm_${where}`, picture: `arm_${where}`, bones: [`arm_${where}`, `forearm_${where}`], ...armPart },
		leg: { name: `leg_${where}`, picture: `leg_${where}`, bones: [`thigh_${where}`, `shin_${where}`], ...leg },
		shoe: { name: `shoe_${where}`, picture: `shoe_${where}`, bones: [`foot_${where}`], ...shoe },
	});
	const [near, far] = [limbs("near"), limbs("far")];
	write(`${folder}/character.json`, {
		skeleton: {
			unit,
			bones: [
				{ name: "pelvis", at: [0, -unit] },
				{ name: "torso", parent: "pelvis", at: [0, 0] },
				{ name: "head", parent: "torso", at: [0, round(-torso.length - torso.chest * 0.7)] },
				{ name: "crown", parent: "head", at: [0, round(-head.neck - 1.5 * r)] },
				...side("far"),
				...side("near"),
			],
		},
		pictures,
		parts: [
			far.arm, far.leg, far.shoe, near.leg, near.shoe,
			{ name: "torso", picture: "torso", bones: ["torso"], joint: [torsoX, shoulder + torso.length],
				...strip(torsoWidth, [0, torsoHeight]) },
			{ name: "head", picture: "head", bones: ["head"], joint: [cx, headHeight - r * 0.42],
				...strip(headWidth, [0, headHeight]) },
			near.arm,
		],
	});
}

// -------------------------------------------------------------------- walk

const WALK = {
	ms: 1000,
	keys: 48,
	travel: 1.1, // how far one round goes
	ground: 0.62, // how much of a round each foot is on the ground
	ahead: 0.03, // how far the middle of a step is in front of the hip
	hip: 0.967, // the height of the hip, and how much it goes up and down
	bob: 0.022,
};
const TAU = 2 * Math.PI;
const degrees = (radians) => (radians * 360) / TAU;

/** [x, y] turned clockwise by an angle in degrees. */
function turn([x, y], angle) {
	const [s, c] = [Math.sin((angle * TAU) / 360), Math.cos((angle * TAU) / 360)];
	return [c * x - s * y, s * x + c * y];
}

/** The foot on the ground, q from 0 to 1: lands on the heel, lies flat, rolls off over the ball. */
function footDown(q) {
	const [land, lift] = [0.16, 0.55];
	let angle = 0;
	if (q < land) angle = -17 * (1 - q / land) ** 2;
	if (q > lift) angle = 46 * ((q - lift) / (1 - lift)) ** 2;
	const middle = WALK.travel * WALK.ground * 0.5 + WALK.ahead;
	const edge = [LEG.tip[0] - LEG.ball[0], LEG.tip[1] - LEG.ball[1]];
	// The point of the sole it stands on, and where that is on the ground.
	let [point, x] = [LEG.ball, middle + LEG.ball[0]];
	if (angle < 0) [point, x] = [LEG.heel, middle + LEG.heel[0]];
	else if (angle > degrees(Math.atan2(-edge[1], edge[0])))
		[point, x] = [LEG.tip, x + Math.hypot(...edge)];
	const [dx, dy] = turn(point, angle);
	return [x - dx, -dy, angle];
}

/** Ankle x, y and the foot's angle at p, from 0 (it lands) to 1 (it lands again, one round on). */
function foot(p) {
	const { ground, travel } = WALK;
	if (p <= ground) return footDown(p / ground);
	// In the air: leaves and arrives with the speed it has on the ground, and is lifted
	// at once, or the toes would skim the ground.
	const STEP = 1e-4;
	const air = 1 - ground;
	const u = (p - ground) / air;
	const further = [travel, 0, 0];
	return footDown(1).map((from, i) => {
		const to = footDown(0)[i] + further[i];
		const leave = ((from - footDown(1 - STEP)[i]) / STEP / ground) * air;
		const arrive = ((footDown(STEP)[i] + further[i] - to) / STEP / ground) * air;
		const lift = i === 1 ? -0.03 * Math.sin(Math.PI * u) : 0;
		return (
			(2 * u ** 3 - 3 * u ** 2 + 1) * from + (u ** 3 - 2 * u ** 2 + u) * leave +
			(3 * u ** 2 - 2 * u ** 3) * to + (u ** 3 - u ** 2) * arrive + lift
		);
	});
}

/** Angles of thigh, shin and foot, each against the one above, with the foot at p. */
function legAngles(p, hipHeight) {
	const [x, y, angle] = foot(p);
	const [dx, dy] = [x - WALK.travel * p, y + hipHeight];
	const far = Math.hypot(dx, dy);
	const { thigh, shin } = LEG;
	if (far > thigh + shin) throw new Error(`walk: the leg is too short at ${p}`);
	const corner = (a, b, c) => Math.acos((a * a + b * b - c * c) / (2 * a * b));
	const thighAngle = degrees(Math.atan2(-dx, dy) - corner(thigh, far, shin));
	const shinAngle = degrees(Math.PI - corner(thigh, shin, far));
	return [thighAngle, shinAngle, angle - thighAngle - shinAngle];
}

function makeWalk() {
	const bones = {};
	const add = (bone, ms, angle) => {
		bones[bone] ??= [];
		bones[bone].push({ ms, angle: round(angle) });
	};
	const root = [];
	for (let i = 0; i < WALK.keys; i++) {
		const p = i / WALK.keys;
		const ms = round(p * WALK.ms, 3);
		// Lowest shortly after a foot has landed, highest over the standing leg.
		const hip = WALK.hip - WALK.bob * Math.cos(2 * TAU * (p - 0.05));
		root.push({ ms, to: [round(WALK.travel * p, 5), round(1 - hip, 5)] });
		for (const [where, q] of [["near", p], ["far", (p + 0.5) % 1]]) {
			const [thigh, shin, foot] = legAngles(q, hip);
			add(`thigh_${where}`, ms, thigh);
			add(`shin_${where}`, ms, shin);
			add(`foot_${where}`, ms, foot);
			// The arm swings against the leg on its side, the forearm a little later.
			add(`arm_${where}`, ms, 24 * Math.cos(TAU * (q - 0.03)));
			add(`forearm_${where}`, ms, -26 + 14 * Math.cos(TAU * (q - 0.09)));
		}
		const sway = Math.cos(2 * TAU * (p - 0.1));
		add("torso", ms, 3 + 1.2 * sway);
		add("head", ms, -2 - 1.2 * Math.cos(2 * TAU * (p - 0.16)));
	}
	write("walk.json", {
		motion: { ms: WALK.ms, loop: true, travel: [WALK.travel, 0], root, bones },
	});
}

makeDummy("dummy", {
	leg: 200,
	torso: { length: 118, chest: 31, hips: 24 },
	arm: { upper: 74, lower: 70, radius: 13 },
	head: { radius: 31, neck: 26 },
	colors: {
		torso: [74, 124, 196],
		legs: [58, 92, 158],
		arms: [126, 170, 228],
		head: [232, 190, 150],
	},
});
makeDummy("dummy-small", {
	leg: 112,
	torso: { length: 88, chest: 34, hips: 30 },
	arm: { upper: 42, lower: 38, radius: 11 },
	head: { radius: 42, neck: 20 },
	colors: {
		torso: [214, 120, 72],
		legs: [158, 82, 52],
		arms: [240, 168, 110],
		head: [240, 206, 168],
	},
});
makeWalk();
