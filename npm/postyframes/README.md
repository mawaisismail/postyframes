# PostyFrames

**A video engine for AI agents, built by AI agents.** One HTML file is one film. PostyFrames checks it, shows it and writes it as an `.mp4`, on your own computer. [Website](https://postyframes.inposty.com), [source and full README](https://github.com/xhusnain/postyframes).

```
npm install postyframes
npx postyframes check film.html
npx postyframes render film.html -o film.mp4
npx postyframes guide
```

This package holds a small starter. The program itself comes as one more package for your system, chosen by npm. There is no install script and no other dependency.

**What it needs:** macOS, Linux (x86_64) or Windows (experimental). `ffmpeg` for sound, video clips, `.webm` and `.mov`; a silent `.mp4` works [without it](https://github.com/xhusnain/postyframes#without-ffmpeg). [uv](https://docs.astral.sh/uv/) for the built-in voice.

On Linux the program also needs fontconfig (`libfontconfig1` on Debian and Ubuntu) and glibc. There is no ready program for Linux on ARM, for Alpine (musl) or for Windows on ARM: [build it yourself](https://github.com/xhusnain/postyframes#build).

## MCP server

A stdio server with the command `npx` and the arguments `-y postyframes mcp`.

## In Node

```js
const { render } = require("postyframes");

const { output, text } = await render("film.html", { output: "film.mp4" });
```

`render(file, options)` starts the program and waits for it. Options: `output` (needed), `args` (more switches, for example `["--draft"]`), `cwd`, `env` and `signal` (an `AbortSignal` that stops it). `text` is what the program said. When the program fails, the promise is rejected with an error that has `exitCode`, `signal` and `text`. `program()` gives the path of the program, for every other command.

Apache-2.0.
