// Playwright has no TAP reporter of its own; the runner reads TAP.
import { relative } from "node:path";
import { stripVTControlCharacters } from "node:util";

export default class {
	#n = 0;
	#count = { pass: 0, fail: 0, skipped: 0 };
	#ms = new Map();

	printsToStdio() {
		return true;
	}

	onTestEnd(test, result) {
		const file = relative(process.cwd(), test.location.file);
		this.#ms.set(file, (this.#ms.get(file) ?? 0) + result.duration);
		const ok = result.status === test.expectedStatus;
		const skipped = result.status === "skipped";
		this.#count[skipped ? "skipped" : ok ? "pass" : "fail"]++;
		console.log(
			`${ok ? "ok" : "not ok"} ${++this.#n} - ${test.title}${skipped ? " # SKIP" : ""}`,
		);
		if (!ok)
			for (const { message = "" } of result.errors) this.#comment(message);
	}

	onError({ message = "" }) {
		this.#count.fail++;
		console.log(`not ok ${++this.#n} - Playwright`);
		this.#comment(message);
	}

	onEnd() {
		for (const [file, ms] of this.#ms)
			console.log(`# file done ${file}\n# file time ${file} ${ms / 1000}`);
		console.log(`1..${this.#n}`);
		for (const [name, n] of Object.entries(this.#count))
			console.log(`# ${name} ${n}`);
	}

	#comment(message) {
		console.log(stripVTControlCharacters(message).replace(/^/gm, "#   "));
	}
}
