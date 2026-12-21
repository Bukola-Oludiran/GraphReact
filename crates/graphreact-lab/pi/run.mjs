// The lab's side of one Pi run, inside the container.
//
// The container has no network at all. Pi is told its model is at a
// port on the container's own loopback, where this script listens. Each
// request Pi makes there is passed to the lab over a socket, and the
// lab, outside, puts it to the real endpoint and passes the reply back
// as it comes. The lab passes chat completions and nothing else.
//
// The workspace is a copy. The task's files are mounted where they
// cannot be written to, at /task, and copied to /workspace as the run
// starts, so /workspace is the same path every time and nothing Pi does
// to it leaves the container. When Pi has ended, what it changed is
// printed as one last line.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, readlinkSync, writeFileSync } from "node:fs";
import http from "node:http";
import net from "node:net";
import { join } from "node:path";

const TASK = "/task";
const WORKSPACE = "/workspace";
const AGENT = "/tmp/agent";
const SOCKET = "/tmp/grx-lab.sock";
const PORT = 8080;
// The most of one changed file that is given whole. A larger file, and
// one that is not text, is given by its size and its SHA-256.
const MOST_CONTENT = 256 * 1024;

function need(name) {
	const value = process.env[name];
	if (value === undefined || value === "") {
		console.error(`grx-lab: ${name} is not set`);
		process.exit(64);
	}
	return value;
}

const MODEL = need("GRX_LAB_MODEL");
const PROMPT = need("GRX_LAB_PROMPT");
const HARD_STOP_MS = Number(need("GRX_LAB_HARD_STOP_MS"));
need("GRX_LAB_SEED");
need("GRX_LAB_SAMPLING");

// The workspace: a copy of the task's files, or nothing.
mkdirSync(WORKSPACE, { recursive: true });
if (existsSync(TASK)) {
	cpSync(TASK, WORKSPACE, { recursive: true });
}

// Pi's own directory, with the one model it may use.
mkdirSync(AGENT, { recursive: true });
writeFileSync(
	join(AGENT, "models.json"),
	JSON.stringify({
		providers: {
			lab: {
				baseUrl: `http://127.0.0.1:${PORT}/v1`,
				api: "openai-completions",
				apiKey: "lab",
				models: [{ id: MODEL }],
			},
		},
	}),
);

// The wire to the lab, and the requests that are out on it.
let wire = null;
let next = 1;
const out = new Map();

function onFrame(frame) {
	const response = out.get(frame.id);
	if (!response) return;
	if (frame.status !== undefined) {
		response.writeHead(frame.status, frame.headers ?? {});
	} else if (frame.chunk !== undefined) {
		response.write(Buffer.from(frame.chunk, "base64"));
	} else if (frame.end) {
		out.delete(frame.id);
		response.end();
	} else if (frame.error !== undefined) {
		out.delete(frame.id);
		if (!response.headersSent) response.writeHead(502, { "content-type": "application/json" });
		response.end(JSON.stringify({ error: { message: frame.error, type: "grx_lab" } }));
	}
}

const wired = new Promise((resolve) => {
	net
		.createServer((socket) => {
			wire = socket;
			let held = "";
			socket.setEncoding("utf8");
			socket.on("data", (text) => {
				held += text;
				for (let at = held.indexOf("\n"); at >= 0; at = held.indexOf("\n")) {
					const line = held.slice(0, at);
					held = held.slice(at + 1);
					if (line !== "") onFrame(JSON.parse(line));
				}
			});
			socket.on("close", () => {
				wire = null;
				for (const response of out.values()) response.destroy();
				out.clear();
			});
			resolve();
		})
		.listen(SOCKET);
});

http
	.createServer((request, response) => {
		const parts = [];
		request.on("data", (part) => parts.push(part));
		request.on("end", () => {
			if (!wire) {
				response.writeHead(502, { "content-type": "application/json" });
				response.end(JSON.stringify({ error: { message: "there is no wire to the lab", type: "grx_lab" } }));
				return;
			}
			const id = next++;
			out.set(id, response);
			// Pi gave the request up: tell the lab, so that it gives up too.
			response.on("close", () => {
				if (out.delete(id) && wire) wire.write(`${JSON.stringify({ id, gone: true })}\n`);
			});
			wire.write(
				`${JSON.stringify({
					id,
					method: request.method,
					path: request.url,
					body: Buffer.concat(parts).toString("base64"),
				})}\n`,
			);
		});
	})
	.listen(PORT, "127.0.0.1");

// Every file under a directory, by its path from it.
function filesUnder(root) {
	const files = new Map();
	const walk = (dir, prefix) => {
		for (const name of readdirSync(dir).sort()) {
			const path = join(dir, name);
			const from = prefix === "" ? name : `${prefix}/${name}`;
			const about = lstatSync(path);
			if (about.isSymbolicLink()) files.set(from, Buffer.from(`link:${readlinkSync(path)}`));
			else if (about.isDirectory()) walk(path, from);
			else if (about.isFile()) files.set(from, readFileSync(path));
		}
	};
	if (existsSync(root)) walk(root, "");
	return files;
}

function changes() {
	const before = filesUnder(TASK);
	const after = filesUnder(WORKSPACE);
	const changed = [];
	for (const [path, bytes] of after) {
		const was = before.get(path);
		if (was && was.equals(bytes)) continue;
		const entry = { path, size: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") };
		if (bytes.length <= MOST_CONTENT) {
			try {
				entry.content = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
			} catch {
				// Not text: its size and its hash stand for it.
			}
		}
		changed.push(entry);
	}
	const removed = [...before.keys()].filter((path) => !after.has(path));
	return { changed, removed };
}

const patience = setTimeout(() => {
	console.error("grx-lab: the lab did not take up the wire");
	process.exit(69);
}, 30_000);
await wired;
clearTimeout(patience);

const pi = spawn(
	process.execPath,
	[
		"/opt/pi/dist/bundle/cli.js",
		"--mode",
		"json",
		"--no-session",
		"--offline",
		"--no-extensions",
		"--extension",
		"/opt/lab/seed.ts",
		"--no-skills",
		"--no-context-files",
		"--provider",
		"lab",
		"--model",
		MODEL,
		PROMPT,
	],
	{
		cwd: WORKSPACE,
		env: { ...process.env, PI_CODING_AGENT_DIR: AGENT, PI_OFFLINE: "1", HOME: "/tmp/home" },
		stdio: ["ignore", "inherit", "inherit"],
	},
);

// Whatever becomes of the lab outside, the run ends by itself.
const hardStop = setTimeout(() => pi.kill("SIGKILL"), HARD_STOP_MS);

pi.on("exit", (code, signal) => {
	clearTimeout(hardStop);
	process.stdout.write(
		`${JSON.stringify({ type: "grx_lab_ended", exit_code: code, signal, ...changes() })}\n`,
		() => process.exit(code ?? 137),
	);
});
