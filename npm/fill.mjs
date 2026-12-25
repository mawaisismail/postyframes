import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.dirname(here);
const { values } = parseArgs({
  options: {
    archives: { type: "string" },
    out: { type: "string" },
    cargo: { type: "string", default: path.join(root, "Cargo.toml") },
  },
});
if (!values.archives || !values.out) {
  throw new Error("Use: node npm/fill.mjs --archives FOLDER --out NEW_FOLDER [--cargo Cargo.toml]");
}

const archives = path.resolve(values.archives);
const out = path.resolve(values.out);
const version = fs.readFileSync(values.cargo, "utf8").match(/^\[package\][^[]*?^version = "(\d+\.\d+\.\d+)"/m)?.[1];
if (!version) throw new Error(`No version found in ${values.cargo}`);
const platforms = JSON.parse(fs.readFileSync(path.join(here, "platforms.json"), "utf8"));
const main = JSON.parse(fs.readFileSync(path.join(here, "postyframes", "package.json"), "utf8"));

function before(one, other) {
  return one.localeCompare(other, "en", { numeric: true }) < 0;
}

function checked(name) {
  const file = path.join(archives, name);
  const wanted = fs.readFileSync(`${file}.sha256`, "utf8").trim().split(/\s+/)[0].toLowerCase();
  const found = createHash("sha256").update(fs.readFileSync(file)).digest("hex");
  if (!/^[0-9a-f]{64}$/.test(wanted) || wanted !== found) {
    throw new Error(`The checksum of ${name} is ${found}, but the release says ${wanted || "nothing"}. No package was made`);
  }
  return file;
}

function unpack(file, folder) {
  fs.mkdirSync(folder);
  if (file.endsWith(".zip") && process.platform !== "win32") execFileSync("unzip", ["-q", file, "-d", folder]);
  else execFileSync("tar", ["-xf", path.basename(file), "-C", folder], { cwd: path.dirname(file) });
}

function put(from, to, mode) {
  if (!fs.lstatSync(from).isFile()) throw new Error(`${from} is not a file`);
  fs.copyFileSync(from, to);
  fs.chmodSync(to, mode);
}

function write(folder, name, value) {
  fs.writeFileSync(path.join(folder, name), typeof value === "string" ? value : `${JSON.stringify(value, null, 2)}\n`);
}

const files = Object.entries(platforms).map(([key, one]) => [key, one, checked(`postyframes-v${version}-${one.archive}`)]);
fs.mkdirSync(path.dirname(out), { recursive: true });
fs.mkdirSync(out);

for (const [key, one, file] of files) {
  const folder = path.join(out, key);
  const raw = path.join(out, `.raw-${key}`);
  unpack(file, raw);
  fs.mkdirSync(path.join(folder, "licenses"), { recursive: true });
  put(path.join(raw, one.program), path.join(folder, one.program), 0o755);
  put(path.join(raw, "postyframes.wasm"), path.join(folder, "postyframes.wasm"), 0o644);
  const others = path.join(raw, "THIRD-PARTY.txt");
  const named = fs.existsSync(others);
  if (named) put(others, path.join(folder, "THIRD-PARTY.txt"), 0o644);
  else if (!before(version, "0.9.34")) throw new Error(`${path.basename(file)} holds no THIRD-PARTY.txt. Every release from v0.9.34 on should have it`);
  else console.warn(`${path.basename(file)} is from before v0.9.34 and holds no THIRD-PARTY.txt. Do not publish this package`);
  fs.rmSync(raw, { recursive: true });
  put(path.join(root, "LICENSE"), path.join(folder, "LICENSE"), 0o644);
  put(path.join(here, "NOTICE"), path.join(folder, "NOTICE"), 0o644);
  put(path.join(root, "assets/icons/LICENSE-lucide.txt"), path.join(folder, "licenses/LICENSE-lucide.txt"), 0o644);
  for (const font of fs.readdirSync(path.join(root, "assets/fonts")).filter((name) => name.endsWith("-OFL.txt"))) {
    put(path.join(root, "assets/fonts", font), path.join(folder, "licenses", font), 0o644);
  }
  write(folder, "README.md", `# PostyFrames for ${one.name}\n\nThe program for [postyframes](https://www.npmjs.com/package/postyframes). Install that package, not this one.\n`);
  write(folder, "package.json", {
    name: `@postyframes/${key}`,
    version,
    description: `The PostyFrames program for ${one.name}`,
    homepage: main.homepage,
    bugs: main.bugs,
    repository: { type: "git", url: main.repository.url, directory: "npm" },
    license: main.license,
    files: [one.program, "postyframes.wasm", "licenses", "NOTICE", ...(named ? ["THIRD-PARTY.txt"] : [])],
    os: [one.os],
    cpu: [one.cpu],
    ...(one.libc && { libc: [one.libc] }),
    engines: main.engines,
    preferUnplugged: true,
    publishConfig: { access: "public" },
  });
}

const folder = path.join(out, "postyframes");
fs.cpSync(path.join(here, "postyframes"), folder, { recursive: true });
put(path.join(root, "LICENSE"), path.join(folder, "LICENSE"), 0o644);
put(path.join(here, "NOTICE"), path.join(folder, "NOTICE"), 0o644);
const { private: _, ...open } = main;
write(folder, "package.json", {
  ...open,
  version,
  optionalDependencies: Object.fromEntries(Object.keys(platforms).map((key) => [`@postyframes/${key}`, version])),
  publishConfig: { access: "public" },
});

for (const name of [...Object.keys(platforms), "postyframes"]) {
  const args = ["pack", path.join(out, name), "--pack-destination", out, "--silent"];
  const made = execFileSync("npm", args, { encoding: "utf8", shell: false }).trim();
  console.log(`${made} ${(fs.statSync(path.join(out, made)).size / 1e6).toFixed(1)} MB`);
}
