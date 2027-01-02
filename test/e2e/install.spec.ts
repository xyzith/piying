// Another project that installs this repo from git with npm and compiles it with its own
// tsc, on a machine without Rust: the recipe of README.md, "From another repo".
import { execFileSync } from "node:child_process";
import {
	cp,
	mkdir,
	mkdtemp,
	readFile,
	realpath,
	rm,
	symlink,
	writeFile,
} from "node:fs/promises";
import { existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { expect, test } from "@playwright/test";
import { run } from "./tool";

const TYPES: Record<string, string> = {
	...{ html: "text/html", js: "text/javascript", json: "application/json" },
	...{ png: "image/png", wasm: "application/wasm" },
};

const MAIN = `import { load, Player } from "../node_modules/piying/web/src/piying.ts";

const canvas = document.querySelector("canvas");
if (!canvas) throw new Error("no canvas");
const puppet = await load({
	character: { url: "dummy/character.json" },
	motion: { url: "walk.json" },
});
const player = new Player(puppet, canvas, {
	view: { x: -200, y: -440, width: 400, height: 480 },
	follow: true,
});
player.play();
document.title = "plays";
`;
const PAGE = `<!doctype html>
<style>body { margin: 0 } canvas { display: block; width: 400px; height: 480px }</style>
<canvas></canvas>
<script type="module" src="src/main.js"></script>
`;
const TSCONFIG = {
	compilerOptions: {
		...{ target: "ES2022", module: "ES2022", moduleResolution: "bundler" },
		...{ lib: ["ES2022", "DOM", "DOM.Iterable"], types: [] },
		...{ rootDir: ".", outDir: "site", rewriteRelativeImportExtensions: true },
		// As strict as such a project may be: the source is checked by its rules.
		...{ strict: true, verbatimModuleSyntax: true, isolatedModules: true },
		...{ noUnusedLocals: true, noUnusedParameters: true },
		...{ noImplicitReturns: true, noFallthroughCasesInSwitch: true },
	},
	include: ["src/**/*.ts", "node_modules/piying/web/src/*.ts"],
};

/** Where a program is that this test itself can run. */
const found = (name: string) =>
	process.env
		.PATH!.split(delimiter)
		.map((folder) => join(folder, name))
		.find(existsSync)!;

test("a project without Rust installs the repo with npm, compiles it with its own tsc, and the character plays [FOX-433 AC12]", async ({
	page,
}) => {
	test.setTimeout(180_000);
	const temp = await mkdtemp(join(tmpdir(), "piying-project-"));
	try {
		// The repo as it lies here, in a commit of its own, so that this also tells
		// something before the commit.
		const repo = join(temp, "piying");
		const git = (...args: string[]) =>
			execFileSync("git", args, { cwd: repo, encoding: "utf8" }).trim();
		const listed = ["ls-files", "-co", "--exclude-standard", "-z"];
		const files = execFileSync("git", listed, { encoding: "utf8" })
			.split("\0")
			.filter((file) => file && existsSync(file));
		for (const file of files) {
			await mkdir(dirname(join(repo, file)), { recursive: true });
			await cp(file, join(repo, file));
		}
		git("init", "--quiet");
		git("add", "--all");
		const who = ["-c", "user.name=test", "-c", "user.email=test@localhost"];
		const how = ["-c", "commit.gpgsign=false", "commit", "--quiet"];
		git(...who, ...how, "--no-verify", "-m", "test: Everything as it is");

		// Only these programs, an empty home, and no registry to be reached.
		const bin = join(temp, "bin");
		await mkdir(bin);
		// The second line is what the shell scripts of git itself call.
		for (const name of [
			...["node", "npm", "git", "sh", "env"],
			...["basename", "cat", "dirname", "grep", "sed", "tr", "uname"],
		])
			await symlink(await realpath(found(name)), join(bin, name));
		const env = {
			...{ PATH: bin, HOME: join(temp, "home"), TMPDIR: temp },
			npm_config_registry: "http://127.0.0.1:9/",
			...{ npm_config_audit: "false", npm_config_fund: "false" },
			...{ npm_config_update_notifier: "false", npm_config_fetch_retries: "0" },
		};
		await mkdir(env.HOME);
		const project = join(temp, "project");
		const inside = { cwd: project, env };
		await mkdir(join(project, "src"), { recursive: true });
		for (const name of ["cargo", "rustc", "rustup"]) {
			const which = ["-c", `command -v ${name}`];
			expect((await run(join(bin, "sh"), which, inside)).code, name).not.toBe(0);
		}
		for (const [name, text] of [
			["package.json", JSON.stringify({ name: "other", private: true })],
			["tsconfig.json", JSON.stringify(TSCONFIG)],
			["src/main.ts", MAIN],
		])
			await writeFile(join(project, name), text);

		const from = `git+file://${repo}#${git("rev-parse", "HEAD")}`;
		const installed = await run(join(bin, "npm"), ["install", from], inside);
		expect(installed.code, installed.stderr).toBe(0);

		// Its own tsc: the version is that of this repo, nothing has to be fetched.
		const tsc = resolve("node_modules/typescript/bin/tsc");
		const compiled = await run(join(bin, "node"), [tsc, "-p", "."], inside);
		expect(compiled.code, compiled.stdout).toBe(0);

		const site = join(project, "site");
		const player = "node_modules/piying/web/src";
		await cp(
			join(project, player, "piying.wasm"),
			join(site, player, "piying.wasm"),
		);
		await writeFile(join(site, "index.html"), PAGE);
		await cp("dist/dummy", join(site, "dummy"), { recursive: true });
		await cp("dist/walk.json", join(site, "walk.json"));

		const errors: string[] = [];
		page.on("pageerror", (error) => errors.push(error.message));
		await page.route(
			(url) => url.pathname.startsWith("/other/"),
			async (route) => {
				const { pathname } = new URL(route.request().url());
				const file = join(site, pathname.slice(7) || "index.html");
				if (!existsSync(file)) return route.fulfill({ status: 404, body: "" });
				return route.fulfill({
					body: await readFile(file),
					contentType: TYPES[file.split(".").pop()!],
				});
			},
		);
		await page.goto("./other/");
		await expect
			.poll(async () => [await page.title(), ...errors])
			.toEqual(["plays"]);

		// Something is drawn, and it moves by itself. Counted in the page: to hand the
		// pixels over takes seconds, and the walk is the same again after one.
		const [drawn, moved] = await page.evaluate(async () => {
			const canvas = document.querySelector("canvas")!;
			const c = new OffscreenCanvas(400, 480).getContext("2d", {
				willReadFrequently: true,
			})!;
			const look = () => {
				c.clearRect(0, 0, 400, 480);
				c.drawImage(canvas, 0, 0);
				return c.getImageData(0, 0, 400, 480).data;
			};
			const first = look();
			const end = performance.now() + 5000;
			let most = 0;
			while (most <= 2000 && performance.now() < end) {
				await new Promise((next) => setTimeout(next, 70));
				const now = look();
				most = Math.max(
					most,
					now.filter((v, i) => Math.abs(v - first[i]) > 50).length,
				);
			}
			return [first.filter((v, i) => i % 4 === 3 && v).length, most];
		});
		expect(drawn).toBeGreaterThan(5000);
		expect(moved).toBeGreaterThan(2000);
		expect(errors).toEqual([]);
	} finally {
		await rm(temp, { recursive: true, force: true });
	}
});
