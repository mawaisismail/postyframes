"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const site = "https://github.com/xhusnain/postyframes";
const supported = ["darwin-arm64", "darwin-x64", "linux-x64", "win32-x64"];
const ready = "There are programs for macOS (Apple and Intel), Linux on x64 with glibc and Windows on x64.";

function musl() {
  if (process.platform !== "linux") return false;
  process.report.excludeNetwork = true;
  const { header, sharedObjects } = process.report.getReport();
  return !header.glibcVersionRuntime && sharedObjects.some((file) => file.includes("musl"));
}

function program() {
  const here = `${process.platform}-${process.arch}`;
  if (!supported.includes(here)) {
    throw new Error(`PostyFrames has no ready program for ${here}. ${ready} To build it yourself, see ${site}#build`);
  }
  const name = `@postyframes/${here}`;
  const file = process.platform === "win32" ? "postyframes.exe" : "postyframes";
  try {
    return path.join(path.dirname(require.resolve(`${name}/package.json`)), file);
  } catch (error) {
    if (error.code !== "MODULE_NOT_FOUND") throw error;
  }
  if (musl()) {
    throw new Error(`PostyFrames has no ready program for Linux with musl, for example Alpine. ${ready} Use an image with glibc, for example Debian, or build it yourself, see ${site}#build`);
  }
  throw new Error(
    `The package ${name} with the PostyFrames program is not installed. npm leaves it out with --omit=optional or --no-optional, and when node_modules or the lock file comes from another system. Install again on this machine with: npm install --include=optional postyframes`,
  );
}

function missing(file) {
  if (process.platform !== "linux") return "";
  const { stderr } = spawnSync(file, ["version"], { encoding: "utf8" });
  const found = /error while loading shared libraries: ([^:]*): cannot open shared object file/.exec(stderr ?? "");
  if (!found) return "";
  const admin = process.getuid() === 0 ? "" : "sudo ";
  const commands = [
    ["apt-get", `${admin}apt-get update && ${admin}apt-get install -y libfontconfig1`],
    ["dnf", `${admin}dnf install -y fontconfig`],
    ["pacman", `${admin}pacman -Syu --noconfirm fontconfig`],
  ];
  const [, command] = (found[1] === "libfontconfig.so.1" && commands.find(([name]) => fs.existsSync(`/usr/bin/${name}`))) || [];
  const cure = command ? `Install it with: ${command}\nThen run the same command again.` : "Install the package of your system that holds it, then run the same command again.";
  return `PostyFrames needs the system library ${found[1]}, and it is missing here. ${cure}`;
}

module.exports = { program, missing };
