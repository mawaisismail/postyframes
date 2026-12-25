# PostyFrames

HTML to video: PostyFrames makes an MP4 from one HTML and CSS file, on your own computer and without a browser. It is a command line program and an MCP server for coding agents such as Claude Code and Codex. It draws films written for it and does not record web pages. [Website](https://postyframes.inposty.com), [source and full README](https://github.com/xhusnain/postyframes).

Save this as `film.html`:

```html
<film width="1280" height="720" fps="30">
  <style>
    film { background: #10243e; color: #fff; font-family: "Inter" }
    .sun { position: absolute; left: 620px; top: 40px; width: 720px; height: 720px; border-radius: 50%; background: #ffb703; animation: rise 1.4s -0.5s both }
    .words { position: absolute; left: 80px; top: 150px; width: 700px }
    h1 { font-size: 160px; line-height: 1; margin: 0; animation: rise 0.6s 0.2s both }
    p { font-size: 42px; margin: 30px 0 0; animation: rise 0.6s 0.6s both }
    @keyframes rise { from { opacity: 0; transform: translateY(200px) } }
  </style>
  <scene duration="4s" camera="1.08">
    <div class="sun"></div>
    <div class="words"><h1>Hello, video</h1><p>One HTML file, one MP4</p></div>
  </scene>
</film>
```

Then, with `ffmpeg` installed:

```
npx -y postyframes check film.html
npx -y postyframes render film.html -o film.mp4
npx -y postyframes guide
```

`check` finds mistakes without rendering, `render` makes the video, `guide` is the manual: read it before you write your own film. In a project: `npm install postyframes`, then the same commands without `-y`.

This package holds a small starter. The program itself comes as one more package for your system, chosen by npm. There is no install script and no other dependency.

**What it needs:** macOS, Linux (x86_64) or Windows (experimental). `ffmpeg` for sound, video clips, `.webm` and `.mov`; a silent `.mp4` works [without it](https://github.com/xhusnain/postyframes#without-ffmpeg). [uv](https://docs.astral.sh/uv/) for the built-in voice.

On Linux the program also needs fontconfig (`libfontconfig1` on Debian and Ubuntu) and glibc. There is no ready program for Linux on ARM, for Alpine (musl) or for Windows on ARM: [build it yourself](https://github.com/xhusnain/postyframes#build).

## MCP server

A stdio server. In the settings of most clients:

```json
{
  "mcpServers": {
    "postyframes": { "command": "npx", "args": ["-y", "postyframes", "mcp"] }
  }
}
```

## In Node

In a file such as `make.mjs`, beside `film.html`:

```js
import { render } from "postyframes";

const { output, text } = await render("film.html", { output: "film.mp4" });
```

`render(file, options)` starts the program and waits for it. Options: `output` (needed), `args` (more switches, for example `["--draft"]`), `cwd`, `env` and `signal` (an `AbortSignal` that stops it). `text` is what the program said. When the program fails, the promise is rejected with an error that has `exitCode`, `signal` and `text`. `program()` gives the path of the program, for every other command. `require("postyframes")` works too.

Apache-2.0.
