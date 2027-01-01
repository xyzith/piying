// Serves dist/ on this machine only: node scripts/serve.mjs [PORT]
// (a page opened as a file may not load modules or WebAssembly).
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dist = fileURLToPath(new URL("../dist/", import.meta.url));
const port = Number(process.argv[2] ?? 8377);
const types = {
	".html": "text/html; charset=utf-8",
	".css": "text/css; charset=utf-8",
	".js": "text/javascript; charset=utf-8",
	".json": "application/json; charset=utf-8",
	".png": "image/png",
	".wasm": "application/wasm",
};

createServer(async (request, response) => {
	try {
		// URL resolves every "..", so the path cannot leave dist/.
		const { pathname } = new URL(request.url, "http://localhost");
		const path = decodeURIComponent(pathname);
		if (path.includes("..")) throw new Error("outside dist/");
		const file = join(dist, path.endsWith("/") ? `${path}index.html` : path);
		const body = await readFile(file);
		response.writeHead(200, {
			"content-type": types[extname(file)] ?? "application/octet-stream",
			"cache-control": "no-store",
		});
		response.end(body);
	} catch {
		// Also the answer while nothing is built: the server itself is up.
		response.writeHead(404).end("not found");
	}
}).listen(port, "127.0.0.1", () => {
	console.log(`http://127.0.0.1:${port}/`);
});
