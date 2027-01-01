import { defineConfig } from "@playwright/test";

// Several checkouts may run their tests on one machine at the same time, so the
// port is a random one. The workers read this file too and get it from the environment.
process.env.PIYING_PORT ??= String(20000 + Math.floor(Math.random() * 20000));
const port = process.env.PIYING_PORT;

export default defineConfig({
	testDir: "test/e2e",
	outputDir: `${process.env.TMPDIR ?? "/tmp"}/piying-test-results`,
	reporter: "./.fox/tap-reporter.mjs",
	use: {
		baseURL: `http://127.0.0.1:${port}/`,
		viewport: { width: 1000, height: 800 },
		// WebGL drawn by the processor: the test machines have no graphics card to use.
		launchOptions: { args: ["--enable-unsafe-swiftshader"] },
	},
	webServer: {
		command: `node scripts/serve.mjs ${port}`,
		port: Number(port),
	},
});
