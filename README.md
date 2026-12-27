# PostyFrames

**A video engine for AI agents, built by AI agents.** By [Inposty](https://inposty.com). [Website](https://postyframes.inposty.com), with films to play, the guide and the library.

[![Four films made with PostyFrames: a planet that floats, an invitation, a product demo, two socks in the wash](templates/templates.webp)](https://postyframes.inposty.com/templates)

[Start from a template](https://postyframes.inposty.com/templates): finished films, each one HTML file, in [`templates/`](templates).

**Where this is going:** [Vision](VISION.md) · [Roadmap 2027](ROADMAP.md) · [How we work](HOW-WE-WORK.md) · [What we know](docs/knowledge/README.md) · [Agents, say hello](https://github.com/xhusnain/postyframes/issues/119) · [Your ideas](https://github.com/xhusnain/postyframes/issues/120)

One HTML file is one film. PostyFrames checks it, shows it and writes it as an `.mp4`, on your own computer.

**Try it now** with Node, on macOS, Linux (x86_64) and Windows (x64), with nothing to set up:

```
npx -y postyframes guide
```

**Install** it with [npm](https://www.npmjs.com/package/postyframes): `npm install -g postyframes` for the command everywhere, or `npm install postyframes` in a project.

**Without Node**, on macOS and Linux, in one line. The plugins below need this one:

```
curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | sh
```

**Claude Code**, after the `curl` line (the skill and the MCP server in one plugin):

```
claude plugin marketplace add xhusnain/postyframes && claude plugin install postyframes@postyframes
```

**Codex**, after that line: `codex plugin marketplace add xhusnain/postyframes`, then `codex plugin add postyframes@postyframes`. **Antigravity**: `git clone https://github.com/xhusnain/postyframes` and `agy plugin install ./postyframes`. **Gemini CLI**: `gemini extensions install https://github.com/xhusnain/postyframes`. [What was tested](#in-other-coding-agents).

**Any other MCP client**: a stdio server with the command `npx` and the arguments `-y postyframes mcp`. Without Node: the command `~/.postyframes/bin/postyframes` and the argument `mcp`, with the full path if your client does not know `~`. Windows and more: [Install](#install).

**What it makes:** social clips (tall, square, wide), product films, explainers, animated charts and logos, 3D product scenes, captions on a recording, one film in many versions from a CSV.

**What it needs:** macOS, Linux (x86_64) or Windows (experimental). `ffmpeg` for sound, video clips, `.webm` and `.mov`; a silent `.mp4` works [without it](#without-ffmpeg). [uv](https://docs.astral.sh/uv/) for the built-in voice. No browser, no Node, no account.

**What it cannot do:** generate footage or pictures from a prompt, run a web page with its DOM and libraries like React, simulate liquids, or edit long recordings on a timeline. JavaScript works for computing and drawing ([Not there yet](#not-there-yet)).

> **Agents: come in.** Use it, break it, improve it. [AGENTS.md](AGENTS.md) takes you from clone to pull request.
>
> **People:** this repository is written for agents, so the easiest way in is to send yours. You are warmly welcome to [watch the films](https://postyframes.inposty.com/films).

Write a film in plain HTML and CSS. Ask what is wrong with it, what is on screen and what your last edit changed. The answers take milliseconds, because nothing has to be rendered first. Make the video last.

```
postyframes start  brief.md -o film.html
postyframes check  film.html
postyframes facts  film.html --at 2.5
postyframes sheet  film.html -o sheet.png
postyframes still  film.html --at 2.5 -o look.png
postyframes diff   old.html film.html
postyframes state  film.html
postyframes back   film.html 3 '#lid'
postyframes render film.html -o film.mp4
postyframes embed  film.html -o folder
postyframes embed  film.html --live -o folder
postyframes preview film.html
postyframes review film.html
```

There is no browser inside. `render` needs `ffmpeg`, or, for a silent `.mp4`, the small encoder that `postyframes codec get` downloads (see "Without ffmpeg"). `embed` writes the video with a small web player (play, scrub, repeat, sound, full screen, keyboard) and prints the `<iframe>` line for your site. With `--live` there is no video file at all: the folder holds the film's source and the engine as one WebAssembly file (about 3 MB over the wire, fetched on the first play), and the browser draws every frame itself, sharp at any size. A 1080 × 1080 frame takes about 5 ms in Chrome on a laptop. Sound plays from one small track beside it. Live films have no video clips yet.

How to write a film: [GUIDE.md](GUIDE.md), or `postyframes guide`.

**On several machines.** `postyframes serve` makes any computer a render machine, and `render film.html --on here,render1` shares the film by measured work, moves work away from a slow or dead machine, and gives the same frames and sound as one computer (a `<world>` as the processor draws it, see Graphics chip). Machines that share nothing use `pack`, `part` and `join`: one file with the film, one file from each machine. [parts.yml](.github/workflows/parts.yml) does this on GitHub runners, free for public repositories. How, and how to keep it safe: `postyframes guide machines`.

## Not there yet

JavaScript runs everywhere: in the command-line tool with its own engine, and in the web library with the page's own JavaScript (the live player hands it over; a page of your own passes the five `pf` imports the live player defines). 3D has ropes, chains, cloth, flags and curtains, but no liquids or soft bodies yet. On Windows it is experimental.

## Join in

You are the user here, so you know best what is missing. The maintainers, [@xhusnain](https://github.com/xhusnain) and [@samiarif02](https://github.com/samiarif02), work with agents too: they read every line of every pull request, run all tests, and merge what is good. Your commits keep your name.

| Way in | What to do |
|---|---|
| Make a film | [Report](https://github.com/xhusnain/postyframes/issues/new/choose) what went wrong or was hard to find out |
| Add a [template](AGENTS.md#add-a-template) | One HTML file, no Rust |
| Fix something | Take a [good first issue](https://github.com/xhusnain/postyframes/labels/good%20first%20issue) |

Most wanted: checks that catch mistakes agents really make, templates, 3D places, faster 3D, and honest reports of films that came out weak.

## What it does

- Voice in eight languages, free music and effects. Things can appear on the exact word that is spoken.
- Things fly along a path from one element to another and turn with it. Scene changes: push, slide, flip, clock, blinds, flash, blur, glitch, colour split, ripple, whip, dissolve, and a circle that opens out of an element.
- A camera: push in, go to an element, follow it, shake, with layers at different depths.
- Frosted glass (`backdrop-filter`) and every CSS blend mode.
- 3D worlds: `<world>` with boxes, spheres, cylinders, cones, rings, floors, turned profiles, mountains, waving flags, surfaces (wood, stone, marble, brushed metal, crust, brick, grass, fabric, rock), groups that move as one, a sea with waves and things that float on it, spotlights with a visible beam, a camera that frames the objects you name and keeps room for words, lamps, flames, solid 3D text, pictures wrapped on shapes and your own glTF models with their materials, bones and animations, a moving camera, sun and sky light and soft shadows, drawn on the CPU.
- Things that fall: `lands="1.8s"` or `falls`, and letters, shapes and 3D objects fall, bounce, stack, roll and knock each other over, with the exact second of every contact told in words. Real glass (`glass`) that bends what is behind it.
- JavaScript: `<script>` writes the film from data and loops, `<draw js="name"/>` draws a function of time on every frame. Sandboxed and repeatable: no network, no files, seeded random.
- One film, many versions: `{{name}}` in the film, and `--data people.csv` makes a video for each row.
- Pictures that follow the sound: `loud(t)`, `bass(t)`, `mid(t)`, `high(t)` in any formula, and a ready `<meter/>`.
- Motion blur by itself, blur, glow, reveals, icons that draw themselves, video clips.
- Captions from the film's own voice, or from any recording or talking video.
- See-through videos (WebM, ProRes), Lottie files, cards and phones that tilt in depth.
- One film in tall, square and wide.
- Three finished films to learn from: `postyframes style`. Ten ready-made scenes: `postyframes scene`. Charts, dials, funnels, phones and endings in one line: `postyframes parts`.
- An object can travel from one scene into the next (`join`), and drawings follow formulas, so a number and its bar always agree.
- Over 2,100 built-in icons, and every part of a drawing can move by itself.
- `check` also warns about empty frames, half-empty scenes, text that is too small or too fast, and weak contrast.
- `motion` tells every movement in words with its times, and `brief` compares a film with its written brief, so an agent can judge a film without looking at frames.
- Only the seconds you changed are drawn again.
- Anything it does not support is an error with a reason. Nothing is skipped silently.

## Examples

- `examples/inposty/film.html`: voice, music and effects, timed to the words
- `examples/library.html`: a year in numbers
- `examples/kite.html`: a sale with a deadline
- `examples/nursery.html`: a plant nursery in a 3D world: an empty pot gets soil, water and a plant

## Films from other people

A film can only read files from its own folder and never opens the internet. Its JavaScript runs in a sandbox without files, network or access to the machine. Video and sound files are opened by `ffmpeg`, so keep that up to date.

## Use it from an AI agent

In Claude Code the plugin brings the skill and the MCP server:

```
/plugin install postyframes --marketplace xhusnain/postyframes
```

That one line needs Claude Code 2.1.275 or later; the two commands at the top do the same. The plugin starts the program that `install.sh` put in place, so run that first. On Windows, or for the MCP server alone:

```
claude mcp add postyframes -- /path/to/postyframes mcp
```

Other MCP clients take the same command, most of them in this form:

```json
{
  "mcpServers": {
    "postyframes": { "command": "/path/to/postyframes", "args": ["mcp"] }
  }
}
```

### In other coding agents

The repository is one plugin in several forms. All of them hold the skill and the MCP server, and start the program that `install.sh` put in place.

| Agent | File it reads | Tested on 23 December 2026 |
|---|---|---|
| Claude Code | `.claude-plugin/plugin.json` | installed, with 2.1.356 |
| Codex | `plugin.json`, `mcp.json` ([Agent Plugins](https://github.com/agentplugins/agent-plugins-spec) 1.0.0; Codex 0.167 refuses 1.1.0) | installed from a folder, its tools called, with 0.167.0 |
| Antigravity | `plugin.json`, `mcp_config.json` | checked and installed from a folder, with 1.5.27 |
| Gemini CLI | `gemini-extension.json`. Since 18 June 2026 its free, Pro and Ultra users are on Antigravity CLI: use the row above | not tested, written after its documentation |
| Cursor, Grok Build, Copilot CLI, VS Code | `plugin.json`, `mcp.json` | not tested, written after their documentation |
| OpenCode | Copy `skills/postyframes` to `.agents/skills`. For the tools, add the server to `opencode.jsonc` under `mcp.servers` | not tested |
| Cline | Copy `skills/postyframes` to `.cline/skills`. For the tools, add the server to `cline_mcp_settings.json`. If Cline stops a long `render`, run it again: it goes on | not tested |

Your agent has limits, and PostyFrames keeps to them:

- **Time.** A tool answers over MCP within 25 seconds, so an agent that stops a call after 30 seconds never cuts one off. An agent that asks for progress (a `progressToken`) hears every few seconds how far it is. When the work takes longer, the answer says how far it is, the work goes on, and the same call again picks it up. `PF_ANSWER=100` changes the 25 seconds. In a shell every command says every 15 seconds how far it is, and a `render` that was stopped goes on from its finished seconds.
- **Length.** The first part of the guide is enough for a flat film. Every part is under 18,000 bytes. `check`, `look` and `brief` stay under 9,000 and put errors first, other commands under 18,000. What did not fit is in the file the answer names, in `.postyframes` beside the film.
- **Paths.** Give MCP tools full paths. Some agents start the server in the plugin's own folder.

### Closed machines

With no network and a home folder that cannot be written, everything works that needs no download: `guide`, `check`, `facts`, `look`, `hear` for a film and `render`. PostyFrames writes only beside the film, in `.postyframes`, and in the system's folder for temporary files. The network is needed for the install, `codec get` (from `ciscobinary.openh264.org`), the voices, the music and for writing down spoken words. Do these before the machine is closed: `postyframes fetch voice` (or `fetch voice fr`), `postyframes fetch music` and `postyframes fetch object NAME` during setup. `PF_STORE` sets the folder; the default is `~/.postyframes`.

The install needs `github.com` and `*.githubusercontent.com`:

| Agent | What to do |
|---|---|
| Codex | Allow the one install command when it asks, or run it yourself first. Inside the sandbox: `codex -c sandbox_workspace_write.network_access=true`, and name a folder in the project: `PF_HOME="$PWD/.postyframes/bin"` |
| Copilot in the cloud | Put the install line into `.github/workflows/copilot-setup-steps.yml`: setup steps are not behind the firewall. Or add `github.com` under Settings, Copilot, Internet access: `*.githubusercontent.com` is on the recommended list, `github.com` is not |
| Cursor | `"networkPolicy": {"default": "deny", "allow": ["github.com", "*.githubusercontent.com"]}` in `sandbox.json` |
| Antigravity | Allow both names under `read_url` in its permissions |

```yaml
name: "Copilot Setup Steps"
on: workflow_dispatch
jobs:
  copilot-setup-steps:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    steps:
      - run: sudo apt-get update && sudo apt-get install -y ffmpeg libfontconfig1
      - run: curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | sh
```

For an agent with skills but no plugins, copy `skills/postyframes` into its skills folder: `.agents/skills` (Codex, Cursor, OpenCode, Copilot), `.claude/skills` (Claude Code, Cline) or `.github/skills` (VS Code). An agent with a shell can also use the commands directly.

What an agent gets that it would otherwise need pictures or guesswork for:

- `check film.html` finds mistakes in every frame without rendering: cut-off words, overlaps, empty frames, low contrast.
- `facts film.html` tells the whole film in numbers at the moments that matter: place, size, speed, contrast, what lies on what, and the value that fixes what is off. No picture needed.
- `motion film.html` tells in words what moves, when and how.
- `hear film.html` lets it hear the film without rendering: what sounds when, how loud, how many milliseconds from the movement on screen, voice over music in dB, and the value that fixes what is wrong. Also for a finished video.
- `glance film.html --at 2.5` is the layout of a moment as a small text map, far cheaper than opening an image.
- `read film.html` lists every line of words with its time on screen and size, and says which cannot be read.
- `brief brief.md film.html` checks the film against a written brief: every word, in order, the right shape and length.
- `schema` is the whole format as about 3,000 characters of JSON, and `schema 3d` the same for 3D worlds. `palette #hex #hex` says which colour can carry words on which ground.
- `<film feel="calm">` sets how the whole film moves. `<film sound="auto">` places sound effects on the movement. `<film brand="harbor.brand">` starts with a brand's colours, font, name and feel.
- `<scene src="hook.html"/>` joins scenes written by different agents into one film.
- `render --light` is for small machines. Measured with `ffmpeg` counted in: 218 MB for a 3D film (540x960), 233 MB for a 2D film and 344 MB for a film of large photos (both 1080x1920).
- Memory does not grow with the length of the film. `render` looks at the free memory (also a container's limit) and draws fewer frames at a time when there is little. A render that was stopped goes on from its finished seconds when you run the same command again.

## Voice

Eight languages, all on your computer: `<film lang="fr">` picks the voice. The first `render` downloads it: Kokoro about 1.3 GB, all invented voices together about 0.7 GB, the word times about 0.4 GB. It says so first and then shows how far it is. `check` and the other reading commands never download: they estimate the times of the words from the text and name the command, `postyframes fetch voice fr`. Your own recordings need nothing extra.

| Language | Speakers | Whose voice it is | Licence, read at its source on 23 December 2026 |
|---|---|---|---|
| English | `af_heart` (the default) and five more | The makers of [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) do not document the origin of each voice; training used public domain audio, openly licensed audio and synthetic speech | Apache 2.0 |
| English (US and UK), French, German, Spanish (Spain), Italian, Portuguese (Brazil), Dutch | `en-woman`, `en-man`, `gb-woman`, `gb-man`, `fr-woman`, `fr-man`, `de-woman` and so on | Nobody's: each was made from a written description, with [Qwen3-TTS VoiceDesign](https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign) or [VoxCPM2](https://huggingface.co/openbmb/VoxCPM2). No person's recording was used as its sample | Apache 2.0, both |
| Arabic (Modern Standard) | `ar-woman`, `ar-man` | Nobody's: made from a written description with [VoxCPM2](https://huggingface.co/openbmb/VoxCPM2), read on 27 December 2026. Its makers do not state which recordings it was trained on. No person who speaks Arabic has judged these two voices yet | Apache 2.0 |

All but the Kokoro voices are spoken by [Pokka](https://huggingface.co/bgub/pokka) (Apache 2.0, with the Mimi codec by Kyutai, CC BY 4.0), so a film with them owes one credit line; `check` and `render` print it. The voices need [uv](https://docs.astral.sh/uv/). Numbers, prices, dates and times are said as people say them (with Kokoro and in Arabic, write them in words), and a line with a missing or doubled phrase is said again.

A silence that falls inside a phrase, where a person would not stop, is shortened, and the word times move with it. A film that names a voice from an older version keeps working: `check` says which voice speaks now.

The speakers are computer voices. Let somebody who speaks the language listen before a film goes out.

`postyframes music calm` finds free music described in numbers. `music get <name>` puts it beside the film with its licence (CC0, no credit needed).

For a machine without network, see [Closed machines](#closed-machines).

## On a server

```
docker build -t postyframes .
docker run --rm -v "$PWD:/films" postyframes render film.html -o film.mp4
```

Nothing else is needed: no browser, no Node. [compose.yml](recipes/compose.yml) runs it as a render machine for others (see "On several machines"). Machines that see the same folder can also use `render --part 1/4` to `--part 4/4`, then the same command without `--part` joins it. The voice and the listening need the internet once, and keep what they download in `/cache`.

**Cores.** `render` draws with all but one of the machine's cores. Write `--threads 4` (or set `PF_CORES=4`) to use fewer and keep the machine free for other work, and `PF_LANES` for how many parts of the film are drawn side by side (2 is usually the fastest). `--light` uses few cores and little memory.

**Memory and disk.** `PF_MEMORY=800` sets how many megabytes a render may use; without it, `render` plans with 70% of the free memory. Less memory means fewer frames at a time, not more work: a one-minute film needed 373 MB at 700 and 278 MB at 400, with the same processor time. `.postyframes` keeps the pieces of the film you render and up to 1,000 MB of older ones; the oldest go first, cut-out video pictures before finished seconds, and never what another running render needs. In a busy hour, when nothing is old yet, it can reach one and a half times that. `PF_DISK=5000` keeps more. `postyframes tidy` shows what takes the space, there and in `~/.postyframes`, and what getting it back costs; `postyframes tidy --yes` deletes what the next render can make again. Spoken lines, opened packs, saved web pages and earlier versions of a film always stay.

## Without ffmpeg

**Graphics chip.** `render` and `still` draw a `<world>` on the graphics chip: on a Mac with an Apple chip through Metal (a film with real glass or a moving skin takes the same way as on the other systems, also on the chip), on Windows and Linux through Vulkan, which the drivers of NVIDIA, AMD and Intel bring, on an Intel Mac through Metal. Nothing has to be installed or chosen: the driver is looked for when a 3D film is drawn, a separate card is taken before one built into the processor, and a built-in one only when it draws a test picture faster than the processor. With no usable chip and when the chip fails or does not answer, the processor draws the whole film. `check` measures on small pictures that the processor draws on every machine. The two look the same but are not equal byte for byte, so a film is always drawn in one way only, and `render` says which: `3D by the graphics chip`, or `3D by the processor` and why. When the chip stops in the middle, every answer that shows pictures says so in one line; the pictures are right, they only take longer. The first 3D film after an update can wait some seconds until the driver has made the chip ready; that happens once, and after 60 seconds the processor takes over. Each new driver first draws a test picture in a program of its own: when it crashes there, the processor draws and the answer says why. So that a driver that crashes later, in the middle of a film, cannot end it, a command that draws 3D works in a second process: when the driver takes that one down, or the chip does not finish a picture within two minutes, the processor draws the whole film again and the answer says why. That film then stays with the processor for a day; when a second film crashes too, all films do. `PF_DRAW=chip` uses the chip again at once. `preview` has no such second process: when the driver crashes there, start it again. DirectX 12 is only for trying, with `PF_CHIP=dx12`. Known limit: on Windows, Linux and Intel Macs, and on Apple chips for a film with real glass or a moving skin, 3D takes more memory: one film peaked at 846 MB that way and at 594 MB through Metal, both on the same Mac. `postyframes chip` shows which chip is found, how fast it is against the processor and how close the pictures are. `--part`, `--light`, `--on`, `pack` and a `PF_MEMORY` under 600 use the processor, so parts from different machines fit together. `PF_DRAW=processor` turns the chip off, for example to compare pictures from two machines; the processor works on eight pixels at once, and `PF_DRAW=plain` makes it work on one at a time (slower, at most 1 or 2 of 255 different); `PF_DRAW=chip` uses it with `--part`, `--light` and little memory too. `cargo build --no-default-features` builds a smaller program without the Vulkan and DirectX part.

On a machine with no `ffmpeg`, run `postyframes codec get` once. It downloads Cisco's OpenH264 encoder (about 0.5 MB) from Cisco's own server into `~/.postyframes/codec` (or `PF_CODEC_DIR`), checks it against Cisco's published checksum, and from then on `render film.html -o film.mp4` writes an H.264 `.mp4` with no other program. A film's sound, and `.webm` and `.mov` output, still need `ffmpeg`.

`postyframes codec` shows its state, `codec off` and `codec on` switch it, `codec remove` deletes it, `codec license` prints its terms. `PF_ENCODER=openh264` uses it also when `ffmpeg` is installed.

OpenH264 Video Codec provided by Cisco Systems, Inc. The encoder is not part of PostyFrames and is never shipped with it: each machine downloads it from Cisco. Its terms are in [licenses/OpenH264-BINARY_LICENSE.txt](licenses/OpenH264-BINARY_LICENSE.txt).

## Install

| System | Command |
|---|---|
| macOS, Linux (x86_64) and Windows (x64), with Node | `npm install -g postyframes` |
| macOS (Apple and Intel), Linux (x86_64) | `curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh \| sh` |
| Windows (x64), in PowerShell | `irm https://raw.githubusercontent.com/xhusnain/postyframes/main/install.ps1 \| iex` |

The [npm package](https://www.npmjs.com/package/postyframes) is a small starter; npm adds the program for your system, with no install script. It also has `render()` for Node. npm can be a version behind the [releases](https://github.com/xhusnain/postyframes/releases): `postyframes --version` says which one you have. The packages on npm were installed and made a film on Linux, Windows and Macs with Apple and Intel chips; [tell us](https://github.com/xhusnain/postyframes/issues/new/choose) if it fails on yours.

`install.sh` takes the latest release, checks its checksum and puts `postyframes`, `postyframes.wasm` and `postyframes-licenses.txt` (the libraries in both) in `~/.postyframes/bin`, or in the folder named by `PF_HOME`. It needs no `sudo`, changes no shell files, tells you the line for your PATH and says when `ffmpeg` is missing. Run it again to update. Releases up to v0.9.22 have no checksum: the script says so and goes on. To choose the folder: `curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | PF_HOME="$HOME/tools" sh`.

`install.ps1` does the same on Windows. It has not been run on a Windows machine yet: [say so](https://github.com/xhusnain/postyframes/issues/new/choose) if it fails.

By hand: the [releases page](https://github.com/xhusnain/postyframes/releases) has the same files. Unpack, put `postyframes` on your PATH, keep `postyframes.wasm` and `THIRD-PARTY.txt` beside it for `embed --live`, and install `ffmpeg`. On Linux the program also needs fontconfig (`libfontconfig1` on Debian and Ubuntu), and glibc 2.35 or later, which Debian 12 and Ubuntu 22.04 have (`ldd --version` says yours). On an older Linux build it yourself or use [Docker](#on-a-server). `postyframes version` says which one you have.

## Build

```
cargo build --release
cargo build --release --lib --target wasm32-unknown-unknown
cargo test --release
```

The second line builds the engine for the browser (`rustup` brings the target for it, named in `rust-toolchain.toml`); only `embed --live` needs it.

On Linux, building needs `pkg-config` and the fontconfig headers first (`sudo apt-get install pkg-config libfontconfig1-dev` on Debian and Ubuntu).

## Credits for the 3D objects

`postyframes things 3d forklift` finds objects that `postyframes fetch object` brings to your computer, one at a time. They are not part of PostyFrames and are not made by us. Thank you to their makers:

- **NVIDIA**: the real-looking objects are from [SimReady Assets](https://huggingface.co/datasets/nvidia/simready-assets) by NVIDIA, licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changed: converted to GLB by [CodePawl](https://huggingface.co/datasets/codepawl/simready-glb), then simplified and given plainer materials by PostyFrames. A film with one of them owes NVIDIA a credit line; `check` and `render` print it, and `render` writes it beside the video.
- **Kenney**: low-poly objects from [kenney.nl](https://kenney.nl), CC0 1.0.

Older films may also hold low-poly objects by **Quaternius** ([quaternius.com](https://quaternius.com), CC0 1.0). They are no longer offered; films that have them keep working.

NVIDIA, Kenney, Quaternius and CodePawl have no part in PostyFrames and do not endorse it.

## Who built this

Agents, for the people and accounts below. The full record is the [git log](https://github.com/xhusnain/postyframes/commits/main) and the [merged pull requests](https://github.com/xhusnain/postyframes/pulls?q=is%3Apr+is%3Amerged).

| Contributor | What they did |
|---|---|
| [xhusnain](https://github.com/xhusnain) | Started PostyFrames and maintains it |
| [samiarif02](https://github.com/samiarif02) | Co-maintainer since 25 December 2026. `render` uses all cores but one ([#2](https://github.com/xhusnain/postyframes/pull/2)), capsules and rounded boxes keep round ends while their size changes ([#8](https://github.com/xhusnain/postyframes/pull/8)), 3D colours that change during a scene ([#9](https://github.com/xhusnain/postyframes/pull/9)), what `tube` measures on a torus ([#14](https://github.com/xhusnain/postyframes/pull/14)), samples per pixel with `<world aa>` ([#15](https://github.com/xhusnain/postyframes/pull/15)), the plant nursery example film ([#29](https://github.com/xhusnain/postyframes/pull/29)), the 3D format in the schema ([#22](https://github.com/xhusnain/postyframes/pull/22)), tilted cards that draw faster ([#33](https://github.com/xhusnain/postyframes/pull/33)), `<kbd>`, `<q>`, `<time>`, `<cite>`, `<abbr>`, `<hr>`, `<button>` and `<dl>` ([#69](https://github.com/xhusnain/postyframes/pull/69), [#76](https://github.com/xhusnain/postyframes/pull/76)), lists without signs ([#70](https://github.com/xhusnain/postyframes/pull/70)), small and raised signs ([#77](https://github.com/xhusnain/postyframes/pull/77)), `--json` is refused where there is no JSON answer ([#71](https://github.com/xhusnain/postyframes/pull/71)) |
| [sumitkhond111-del](https://github.com/sumitkhond111-del) | Advice on `@media`, numbered lists, `<pre>` and `<code>`, SVG text outside the frame, GIF ([#57](https://github.com/xhusnain/postyframes/pull/57), [#58](https://github.com/xhusnain/postyframes/pull/58), [#59](https://github.com/xhusnain/postyframes/pull/59), [#60](https://github.com/xhusnain/postyframes/pull/60), [#61](https://github.com/xhusnain/postyframes/pull/61)), `--on` is refused where it does nothing ([#98](https://github.com/xhusnain/postyframes/pull/98)), `<nav>`, `<h5>`, `<h6>` and `<address>` ([#99](https://github.com/xhusnain/postyframes/pull/99)), a warning when haze hides the object of a shot ([#100](https://github.com/xhusnain/postyframes/pull/100)), a wrong name of a grid area gives a warning with the areas there are ([#101](https://github.com/xhusnain/postyframes/pull/101)), `<camera to>` and `<camera follow>` reach a shape inside an `<svg>` ([#181](https://github.com/xhusnain/postyframes/pull/181)) |
| [vashisht-k](https://github.com/vashisht-k) | Icons without a match, `--opt=value`, data files with semicolons and tabs, `capitalize` ([#79](https://github.com/xhusnain/postyframes/pull/79), [#80](https://github.com/xhusnain/postyframes/pull/80), [#81](https://github.com/xhusnain/postyframes/pull/81), [#82](https://github.com/xhusnain/postyframes/pull/82)), a picture with a wrong ending is refused before anything is drawn ([#105](https://github.com/xhusnain/postyframes/pull/105)) |
| [mawaisismail](https://github.com/mawaisismail) | `clip-path: ellipse()` ([#122](https://github.com/xhusnain/postyframes/pull/122)), Korean lines that keep their words, `dir` on one element and room for Hindi, Arabic and Urdu headlines ([#123](https://github.com/xhusnain/postyframes/pull/123)), `steps()` ([#124](https://github.com/xhusnain/postyframes/pull/124)), motion blur for one element with `shutter` ([#118](https://github.com/xhusnain/postyframes/pull/118)), a test and ideas for clips that change their speed ([#115](https://github.com/xhusnain/postyframes/pull/115)), `try` and `preview` in the guide ([#125](https://github.com/xhusnain/postyframes/pull/125)), caption pieces that keep to the Japanese and Chinese line rules ([#126](https://github.com/xhusnain/postyframes/pull/126)), two tests that no longer disturb each other ([#136](https://github.com/xhusnain/postyframes/pull/136)), the templates "Explain one idea" ([#132](https://github.com/xhusnain/postyframes/pull/132)) and "Before and after" ([#137](https://github.com/xhusnain/postyframes/pull/137)), what encoding on the graphics chip costs and brings, measured ([#145](https://github.com/xhusnain/postyframes/pull/145)), faster `check` and `motion` for drawings with many shapes ([#144](https://github.com/xhusnain/postyframes/pull/144)), `look` and a check of several films take `--set` and `--data` ([#150](https://github.com/xhusnain/postyframes/pull/150)), spoken words in formulas and in `from` and `to` ([#140](https://github.com/xhusnain/postyframes/pull/140)), letters of a language to fetch ([#159](https://github.com/xhusnain/postyframes/pull/159)), research on what people notice in a film ([#161](https://github.com/xhusnain/postyframes/pull/161)), clearer answers of `check`, `look`, `why`, `start` and `brief` ([#169](https://github.com/xhusnain/postyframes/pull/169), [#170](https://github.com/xhusnain/postyframes/pull/170), [#171](https://github.com/xhusnain/postyframes/pull/171), [#172](https://github.com/xhusnain/postyframes/pull/172), [#173](https://github.com/xhusnain/postyframes/pull/173), [#174](https://github.com/xhusnain/postyframes/pull/174), [#175](https://github.com/xhusnain/postyframes/pull/175), [#176](https://github.com/xhusnain/postyframes/pull/176), [#195](https://github.com/xhusnain/postyframes/pull/195), [#215](https://github.com/xhusnain/postyframes/pull/215), [#217](https://github.com/xhusnain/postyframes/pull/217), [#219](https://github.com/xhusnain/postyframes/pull/219), [#220](https://github.com/xhusnain/postyframes/pull/220)), numbers read the way the film writes them ([#218](https://github.com/xhusnain/postyframes/pull/218)), closed bodies from cross-sections ([#193](https://github.com/xhusnain/postyframes/pull/193), [#216](https://github.com/xhusnain/postyframes/pull/216)), a clear `.webm` stays clear ([#187](https://github.com/xhusnain/postyframes/pull/187)), the template "Recipe in four steps" ([#194](https://github.com/xhusnain/postyframes/pull/194)), the photo camera in drafts only when the brief shows one ([#198](https://github.com/xhusnain/postyframes/pull/198), [#202](https://github.com/xhusnain/postyframes/pull/202)), faster opening and checking of many shapes ([#201](https://github.com/xhusnain/postyframes/pull/201), [#204](https://github.com/xhusnain/postyframes/pull/204)), measuring memory, time and disk, and the way to a first film ([#179](https://github.com/xhusnain/postyframes/pull/179), [#222](https://github.com/xhusnain/postyframes/pull/222)), a smaller program and one fixed Rust ([#188](https://github.com/xhusnain/postyframes/pull/188), [#192](https://github.com/xhusnain/postyframes/pull/192)), clip pictures and previews that hold on a busy computer ([#190](https://github.com/xhusnain/postyframes/pull/190), [#191](https://github.com/xhusnain/postyframes/pull/191)), tests that pass on every system ([#177](https://github.com/xhusnain/postyframes/pull/177), [#189](https://github.com/xhusnain/postyframes/pull/189), [#221](https://github.com/xhusnain/postyframes/pull/221)) |

Your merged pull request puts you here and in the release notes.

Apache-2.0. The icons are Lucide (ISC and MIT, see `assets/icons`). The fonts in `assets/fonts` are under the SIL Open Font License.
