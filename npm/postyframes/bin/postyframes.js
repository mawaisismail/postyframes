#!/usr/bin/env node
"use strict";

const { spawn } = require("node:child_process");
const os = require("node:os");
const { program } = require("../program.js");

const windows = process.platform === "win32";
const signals = windows ? ["SIGINT", "SIGBREAK", "SIGHUP"] : ["SIGINT", "SIGTERM", "SIGHUP", "SIGQUIT"];

function fail(error) {
  process.stderr.write(`${error.message}\n`);
  process.exit(1);
}

function start(file) {
  const child = spawn(file, process.argv.slice(2), { stdio: "inherit" });
  const pass = (signal) => {
    if (!windows) child.kill(signal);
  };
  for (const signal of signals) process.on(signal, pass);
  child.on("error", fail);
  child.on("exit", (code, signal) => {
    for (const name of signals) process.removeListener(name, pass);
    if (code === 127 && process.platform === "linux") {
      process.stderr.write("On Linux the program also needs fontconfig (libfontconfig1 on Debian and Ubuntu).\n");
    }
    if (signals.includes(signal)) process.kill(process.pid, signal);
    else process.exitCode = signal ? 128 + os.constants.signals[signal] : code;
  });
}

let file;
try {
  file = program();
} catch (error) {
  fail(error);
}
start(file);
