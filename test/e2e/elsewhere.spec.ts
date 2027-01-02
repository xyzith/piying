// The tool as another repo gets it: by the very line in docs/tool.md.
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { nativePoses } from "./piying";
import {
	ballJointed,
	bodyHeight,
	expectRun,
	type Numbers,
	RUN,
	readJson,
	run,
	twoRounds,
	writeCharacter,
} from "./tool";

// It compiles the tool and what it depends on.
test.describe.configure({ timeout: 600_000 });

const git = async (...args: string[]) => {
	const { code, stdout, stderr } = await run("git", args);
	expect(code, stderr).toBe(0);
	return stdout.trim();
};

/** The user's programs, but none of their logins: an empty home, no keys, no questions. */
function withoutLogin(home: string): NodeJS.ProcessEnv {
	const env: NodeJS.ProcessEnv = {};
	for (const [name, value] of Object.entries(process.env))
		if (!/^(GIT_|GH_|GITHUB_|SSH_|CARGO_TARGET_DIR$|CARGO_REGISTR)/.test(name))
			env[name] = value;
	return {
		...env,
		HOME: home,
		XDG_CONFIG_HOME: join(home, ".config"),
		// Where the crates and the compiler already are.
		CARGO_HOME: process.env.CARGO_HOME ?? join(homedir(), ".cargo"),
		RUSTUP_HOME: process.env.RUSTUP_HOME ?? join(homedir(), ".rustup"),
		PATH: `${homedir()}/.cargo/bin:${process.env.PATH}`,
		GIT_CONFIG_GLOBAL: "/dev/null",
		GIT_CONFIG_NOSYSTEM: "1",
		GIT_TERMINAL_PROMPT: "0",
		GIT_ASKPASS: "false",
		GIT_SSH_COMMAND: "false",
	};
}

test("another repo without a login makes a motion with the line from the docs [FOX-399 AC7]", async () => {
	const docs = await readFile("docs/tool.md", "utf8");
	const lines = [...docs.matchAll(/```bash\n([^`]*)```/g)]
		.map(([, text]) => text.trim())
		.filter((text) => text.includes("cargo install"));
	expect(lines, "commands with cargo install in docs/tool.md").toHaveLength(1);
	const [line] = lines;
	expect(line).not.toMatch(/sudo/);
	const url = line.match(/--git (\S+)/)![1];
	const { protocol, username, password } = new URL(url);
	expect([protocol, username, password]).toEqual(["https:", "", ""]);
	expect(line).toMatch(/--rev REV\b/);

	const folder = await mkdtemp(join(tmpdir(), "piying-elsewhere-"));
	try {
		// The commit under test is not on GitHub yet: take it from a copy of this repo,
		// on a branch, for cargo does not find a commit that is on none.
		const source = join(folder, "piying.git");
		await git("init", "--quiet", "--bare", source);
		await git("push", "--quiet", source, "HEAD:refs/heads/main");
		const here = line
			.replace(url, `file://${source}`)
			.replace("--rev REV", `--rev ${await git("rev-parse", "HEAD")}`);

		const [home, repo] = [join(folder, "home"), join(folder, "repo")];
		await mkdir(home);
		const character = ballJointed();
		const path = await writeCharacter(repo, character);
		await git("init", "--quiet", repo);
		// The demo's numbers, but for what this character has no parts for.
		const { soft, hem, blur, ...numbers } = await readJson<
			Numbers & Record<"soft" | "hem" | "blur", unknown>
		>(RUN);
		await writeFile(join(repo, "run.numbers.json"), JSON.stringify(numbers));
		const env = withoutLogin(home);
		const first = await run("bash", ["-c", here], { cwd: repo, env });
		expect(first.code, first.stderr).toBe(0);

		const out = join(repo, "run.json");
		const body = await bodyHeight(path, folder);
		const poses = await nativePoses(path, out, twoRounds(numbers.ms));
		expectRun(character, poses, numbers, body, "foot");

		// From now on the line finds the tool in place.
		await rm(out);
		const start = Date.now();
		const again = await run("bash", ["-c", here], { cwd: repo, env });
		expect(again.code, again.stderr).toBe(0);
		expect(Date.now() - start).toBeLessThan(20_000);
		expect((await readJson<{ motion: object }>(out)).motion).toBeTruthy();
	} finally {
		await rm(folder, { recursive: true, force: true });
	}
});
