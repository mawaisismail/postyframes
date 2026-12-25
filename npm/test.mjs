import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const packages = path.resolve(process.argv[2] ?? "");
const expected = process.argv[3] ?? "works";
const windows = process.platform === "win32";
const names = fs.readdirSync(packages).filter((name) => name.endsWith(".tgz"));
const base = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), "postyframes npm "));
const metas = new Map();
const asked = [];

const server = http.createServer((request, response) => {
  const name = decodeURIComponent(request.url.slice(1));
  if (name.startsWith("files/")) return fs.createReadStream(path.join(packages, path.basename(name))).pipe(response);
  asked.push(name);
  const meta = metas.get(name);
  response.writeHead(meta ? 200 : 404, { "content-type": "application/json" });
  response.end(JSON.stringify(meta ?? { error: "not found" }));
});
server.listen(0, "127.0.0.1");
await once(server, "listening");
const registry = `http://127.0.0.1:${server.address().port}/`;

for (const file of names) {
  const folder = file.replace(/^postyframes-(?=\D)|-\d+\.\d+\.\d+\.tgz$/g, "");
  const meta = JSON.parse(fs.readFileSync(path.join(packages, folder, "package.json"), "utf8"));
  const integrity = `sha512-${createHash("sha512").update(fs.readFileSync(path.join(packages, file))).digest("base64")}`;
  metas.set(meta.name, {
    name: meta.name,
    "dist-tags": { latest: meta.version },
    versions: { [meta.version]: { ...meta, dist: { tarball: `${registry}files/${file}`, integrity } } },
  });
}
assert.equal(metas.size, 5);
const version = metas.get("postyframes")["dist-tags"].latest;

const home = path.join(base, "home");
fs.mkdirSync(home);
const env = { ...process.env, HOME: home, USERPROFILE: home, npm_config_cache: path.join(base, "cache"), npm_config_registry: registry, npm_config_update_notifier: "false", npm_config_audit: "false", npm_config_fund: "false", PF_CORES: "2" };

function run(command, args, cwd, more = {}) {
  const words = windows ? args.map((word) => (/[\s()]/.test(word) ? `"${word}"` : word)) : args;
  return new Promise((resolve, reject) => {
    const child = spawn(command, words, { cwd, env: { ...env, ...more }, shell: windows, stdio: ["ignore", "pipe", "pipe"] });
    let text = "";
    child.stdout.on("data", (part) => (text += part));
    child.stderr.on("data", (part) => (text += part));
    child.on("error", reject);
    child.on("close", (code, signal) => resolve({ code, signal, text }));
  });
}

async function project(name, ...flags) {
  const folder = path.join(base, name);
  fs.mkdirSync(folder);
  fs.writeFileSync(path.join(folder, "package.json"), "{}");
  const made = await run("npm", ["install", "postyframes", ...flags], folder);
  assert.equal(made.code, 0, made.text);
  const scope = path.join(folder, "node_modules/@postyframes");
  return { folder, found: fs.existsSync(scope) ? fs.readdirSync(scope) : [] };
}

function passed(text) {
  console.log(`ok  ${text}`);
}

async function gone(check) {
  for (let i = 0; i < 100; i += 1) {
    if (!check()) return true;
    await sleep(100);
  }
  return false;
}

function film(seconds, text = "Ready") {
  return `<film width="540" height="540" fps="30"><scene duration="${seconds}s" camera="1.06"><h1>${text}</h1></scene></film>`;
}

async function works() {
  const here = `${process.platform}-${process.arch}`;
  const { folder, found } = await project("a project (1)");
  assert.deepEqual(found, [here]);
  passed(`npm install brings only @postyframes/${here}`);
  const starter = path.join(folder, "node_modules/postyframes/bin/postyframes.js");
  const { render, program } = createRequire(path.join(folder, "x.js"))("postyframes");

  const said = await run("npx", ["postyframes", "--version"], folder);
  assert.equal(said.code, 0, said.text);
  assert.ok(said.text.includes(version), said.text);
  passed(`npx postyframes --version: ${said.text.trim()}`);

  const empty = path.join(base, "empty");
  fs.mkdirSync(empty);
  const fresh = await run("npx", ["-y", "postyframes", "--version"], empty);
  assert.ok(fresh.code === 0 && fresh.text.includes(version), fresh.text);
  passed("npx -y postyframes works without an install");

  const films = path.join(folder, "my films");
  fs.mkdirSync(films);
  const manual = fs.readFileSync(path.join(folder, "node_modules/postyframes/README.md"), "utf8");
  fs.writeFileSync(path.join(films, "my film.html"), manual.match(/```html\r?\n([^]*?)```/)[1]);
  fs.writeFileSync(path.join(films, "broken.html"), "<film><scene><nonsense");
  const good = await run("npx", ["postyframes", "check", "my films/my film.html"], folder);
  assert.equal(good.code, 0, good.text);
  const bad = await run("npx", ["postyframes", "check", "my films/broken.html"], folder);
  const direct = spawnSync(program(), ["check", "my films/broken.html"], { cwd: folder, env });
  assert.ok(direct.status > 0);
  assert.equal(bad.code, direct.status, bad.text);
  passed(`exit codes pass through: 0 and ${bad.code}`);

  await everywhere(films, direct.status);

  if (spawnSync("ffmpeg", ["-version"], { env }).error) {
    const got = await run("npx", ["postyframes", "codec", "get"], folder);
    assert.equal(got.code, 0, got.text);
    passed("there is no ffmpeg here: postyframes codec get brings the small encoder");
  }
  const made = await run("npx", ["postyframes", "render", "my films/my film.html", "-o", "my films/my film.mp4"], folder);
  assert.equal(made.code, 0, made.text);
  assert.ok(fs.statSync(path.join(films, "my film.mp4")).size > 1000);
  passed("render writes an .mp4 of the film in the README, in folders with spaces");

  const answer = await render("my film.html", { output: "from node.mp4", cwd: films, env: { ...env } });
  assert.ok(fs.statSync(answer.output).size > 1000 && answer.text);
  await assert.rejects(render("broken.html", { output: "no.mp4", cwd: films, env }), (error) => error.exitCode > 0 && error.text.length > 0);
  passed("render() in Node gives the file, and an error with the exit code");

  const mcp = spawn(process.execPath, [starter, "mcp"], { cwd: folder, env, stdio: ["pipe", "pipe", "inherit"] });
  const lines = [];
  let rest = "";
  mcp.stdout.setEncoding("utf8").on("data", (part) => {
    const all = (rest + part).split("\n");
    rest = all.pop();
    lines.push(...all.filter(Boolean).map((line) => JSON.parse(line)));
  });
  const closed = once(mcp, "exit");
  const tell = (message) => mcp.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
  tell({ id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "1" } } });
  tell({ method: "notifications/initialized" });
  tell({ id: 2, method: "tools/list" });
  assert.ok(await gone(() => !lines.some((line) => line.id === 2)), "the MCP server did not answer");
  const tools = lines.find((line) => line.id === 2).result.tools.length;
  assert.equal(lines.find((line) => line.id === 1).result.serverInfo.name.toLowerCase(), "postyframes");
  assert.ok(tools > 0);
  mcp.stdin.end();
  const [ended] = await closed;
  assert.equal(ended, 0);
  passed(`the MCP server answers over stdio with ${tools} tools, and ends with its input`);

  if (!windows) await signals(folder, starter, render);
  else console.log("not run  Ctrl-C on Windows");

  const without = await project("without", "--omit=optional");
  assert.deepEqual(without.found, []);
  const missing = await run("npx", ["postyframes", "--version"], without.folder);
  assert.equal(missing.code, 1);
  assert.match(missing.text, /npm install --include=optional postyframes/);
  passed("a missing program package is said clearly");

  const { text } = await run("npm", ["--version"], folder);
  if (Number.parseInt(text, 10) < 11) return console.log(`not run  the choice for other systems, npm ${text.trim()} is too old for this test`);
  for (const [name, flags, wanted] of [
    ["mac", ["--os=darwin", "--cpu=arm64"], ["darwin-arm64"]],
    ["intel", ["--os=darwin", "--cpu=x64"], ["darwin-x64"]],
    ["linux", ["--os=linux", "--cpu=x64", "--libc=glibc"], ["linux-x64"]],
    ["alpine", ["--os=linux", "--cpu=x64", "--libc=musl"], []],
    ["arm", ["--os=linux", "--cpu=arm64", "--libc=glibc"], []],
    ["windows", ["--os=win32", "--cpu=x64"], ["win32-x64"]],
  ]) {
    assert.deepEqual((await project(`for ${name}`, ...flags)).found, wanted, name);
  }
  passed("npm chooses the right package for each system");
}

async function everywhere(films, broken) {
  const prefix = path.join(base, "global folder");
  fs.mkdirSync(prefix);
  const bin = windows ? prefix : path.join(prefix, "bin");
  const key = Object.keys(env).find((name) => name.toUpperCase() === "PATH");
  const more = { npm_config_prefix: prefix, [key]: `${bin}${path.delimiter}${env[key]}` };
  const made = await run("npm", ["install", "-g", "postyframes"], base, more);
  assert.equal(made.code, 0, made.text);
  assert.ok(fs.existsSync(path.join(bin, windows ? "postyframes.cmd" : "postyframes")), fs.readdirSync(prefix).join(" "));
  for (const word of ["--version", "version"]) {
    const said = await run("postyframes", [word], base, more);
    assert.ok(said.code === 0 && said.text.includes(version), said.text);
  }
  const good = await run("postyframes", ["check", "my film.html"], films, more);
  assert.equal(good.code, 0, good.text);
  const bad = await run("postyframes", ["check", "broken.html"], films, more);
  assert.equal(bad.code, broken, bad.text);
  passed("npm install -g postyframes: the program starts by its name, version and check work");
}

function members(group) {
  const list = spawnSync("ps", ["-A", "-o", "pid=,pgid=,stat=,command="], { encoding: "utf8" }).stdout;
  return list.split("\n").map((line) => line.trim()).filter((line) => {
    const [, pgid, state] = line.split(/\s+/);
    return Number(pgid) === group && !state.startsWith("Z");
  });
}

async function signals(folder, starter, render) {
  fs.writeFileSync(path.join(folder, "long.html"), film(600, "Long"));
  for (const [name, whole] of [["SIGINT", true], ["SIGINT", false], ["SIGTERM", false], ["SIGHUP", false]]) {
    const child = spawn(process.execPath, [starter, "render", "long.html", "-o", "long.mp4"], { cwd: folder, env, stdio: "ignore", detached: true });
    const closed = once(child, "exit");
    assert.ok(await gone(() => members(child.pid).length < 2), "the program did not start");
    await sleep(1500);
    const before = members(child.pid).length;
    assert.ok(before >= 2, "the render ended too early");
    process.kill(whole ? -child.pid : child.pid, name);
    const [, signal] = await closed;
    assert.equal(signal, name);
    assert.ok(await gone(() => members(child.pid).length > 0), members(child.pid).join("\n"));
    passed(`${name} to ${whole ? "the whole group, as Ctrl-C does" : "the starter alone"} ends all ${before} processes`);
  }
  const stop = new AbortController();
  const work = render("long.html", { output: "long.mp4", cwd: folder, env, signal: stop.signal });
  setTimeout(() => stop.abort(), 1500);
  await assert.rejects(work, { name: "AbortError" });
  passed("render() stops with an AbortSignal");
}

async function refuses(pattern) {
  const { folder, found } = await project("refused");
  assert.deepEqual(found, []);
  const said = await run("npx", ["postyframes", "--version"], folder);
  assert.equal(said.code, 1, said.text);
  assert.match(said.text, pattern);
  passed(`the refusal is clear: ${said.text.trim()}`);
}

async function bare() {
  const { folder } = await project("bare");
  const { render } = createRequire(path.join(folder, "x.js"))("postyframes");
  const said = await run("npx", ["postyframes", "--version"], folder);
  assert.equal(said.code, 127, said.text);
  const command = /libfontconfig\.so\.1, and it is missing here\. Install it with: (.+)\n/.exec(said.text)?.[1];
  assert.ok(command, said.text);
  fs.writeFileSync(path.join(folder, "film.html"), film(1));
  await assert.rejects(render("film.html", { output: "film.mp4", cwd: folder }), (error) => error.exitCode === 127 && error.message.includes(command));
  passed(`the missing library is named, with its cure: ${command}`);
  const cured = await run("sh", ["-c", command], folder);
  assert.equal(cured.code, 0, cured.text);
  const again = await run("npx", ["postyframes", "--version"], folder);
  assert.ok(again.code === 0 && again.text.includes(version), again.text);
  passed("after that command the program starts");
}

try {
  if (expected === "works") await works();
  else if (expected === "bare") await bare();
  else if (expected === "musl") await refuses(/no ready program for Linux with musl/);
  else if (expected === "arm") await refuses(/no ready program for linux-arm64/);
  else throw new Error(`Unknown: ${expected}`);
  assert.deepEqual([...new Set(asked)].filter((name) => !name.includes("postyframes")), []);
  passed("nothing else was asked of the registry");
} finally {
  server.close();
  server.closeAllConnections();
  fs.rmSync(base, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
}
