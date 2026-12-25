"use strict";

const { spawn } = require("node:child_process");
const path = require("node:path");
const { program, missing } = require("./program.js");

async function render(file, options = {}) {
  const { output, args = [], cwd = process.cwd(), env = process.env, signal } = options;
  if (typeof file !== "string" || !file) throw new TypeError("render needs the path of a film: render(\"film.html\", { output: \"film.mp4\" })");
  if (typeof output !== "string" || !output) throw new TypeError("render needs options.output, for example \"film.mp4\"");
  const target = path.resolve(cwd, output);
  const binary = program();
  const child = spawn(binary, ["render", path.resolve(cwd, file), "-o", target, ...args], {
    cwd,
    env,
    signal,
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
  let text = "";
  for (const stream of [child.stdout, child.stderr]) {
    stream.setEncoding("utf8");
    stream.on("data", (part) => (text += part));
  }
  return new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("close", (code, ended) => {
      if (code === 0) return resolve({ output: target, text });
      const how = ended ? `was ended by ${ended}` : `ended with code ${code}`;
      const cure = code === 127 ? missing(binary) : "";
      reject(Object.assign(new Error(`postyframes render ${how}\n${text}${cure}`.trim()), { exitCode: code, signal: ended, text }));
    });
  });
}

exports.render = render;
exports.program = program;
