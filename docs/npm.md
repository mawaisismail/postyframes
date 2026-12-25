# PostyFrames on npm

State on 25 December 2026: the packages of v0.9.34 are tested on every system, nothing is published. The first publish by the owner is next. The switch for publishing from GitHub is off.

## How people install it

These work once the packages are on npm.

| Command | What it does |
|---|---|
| `npx -y postyframes check film.html` | runs it without an install; npm keeps the download in its cache |
| `npm install -g postyframes` | installs it for every folder, then `postyframes check film.html` |
| `npm install postyframes` | puts it into one project, then `npx postyframes check film.html`, or `render()` in Node |

When `npm install -g` ends with `EACCES`, the global folder of npm belongs to the system, as with the Node of many Linux distributions. Use `npx`, or [a folder of your own](https://docs.npmjs.com/resolving-eacces-permissions-errors-when-installing-packages-globally), rather than `sudo`.

On a Linux without fontconfig the program cannot start. The starter, `render()` and `install.sh` then name the library and the command that brings it, for apt, dnf and pacman. `npm.yml` runs that command in bare images; only for pacman it adds `--noconfirm`, which people do not get, because `-Syu` upgrades the whole system.

## How it is built

- `npm/postyframes` is the package people install: a starter, `render()` for Node, the MCP server through `postyframes mcp`. No dependency besides the four program packages, no install script.
- `@postyframes/darwin-arm64`, `darwin-x64`, `linux-x64` and `win32-x64` hold the program, `postyframes.wasm`, LICENSE, NOTICE, `THIRD-PARTY.txt` and the licences of the icons and fonts. npm installs only the one that fits.
- `node npm/fill.mjs --archives FOLDER --out NEW_FOLDER` makes the packages from the archives of a release. It checks every sha256 before it writes anything, and takes the version from `Cargo.toml`. An archive of another version is an error. So is one from v0.9.34 or later without `THIRD-PARTY.txt`; for older ones it gives a warning, and those packages are only for trying. It runs on macOS and Linux.
- `node npm/test.mjs NEW_FOLDER` installs them from a small registry on this computer, with its own home folder and npm cache, and tries them: in a project, with `npx -y`, and with `npm install -g` into a prefix folder of its own, so the global one of the computer stays as it is. Without `ffmpeg` it fetches the small encoder with `postyframes codec get` first.
- `.github/workflows/npm.yml` does both on Linux, macOS (Apple and Intel), Windows, Debian 12, Alpine and Linux on ARM. The last two must be refused with a clear message.

## Licences of the libraries

`python3 tools/licences.py` writes `licenses/THIRD-PARTY.txt`: every Rust library in the program or in `postyframes.wasm`, for which system, and its licence text. Libraries that only help to build are left out. `--check` makes the file again and compares; `test.yml` and `release.yml` run it, so a changed `Cargo.lock` without a new file stops both. The script also stops at a licence that is not on its list and at a library without a text.

- `cssparser`, `dtoa-short` and `selectors` are under the Mozilla Public License 2.0. It allows this use; people must be told where the source code of these three is, and the file does that. All others can be used under a permissive licence.
- No text in the published library, so the one of its repository is kept in `tools/licences`: `block2`, `objc2`, `objc2-encode`, `objc2-foundation`, `rquickjs-core`, `rquickjs-sys`, `taffy`.
- `openh264` and `openh264-sys2` have no text in their repository either. Their README names BSD-2 and Ralf Biedert; the usual text with that name is used.

## Facts, with sources (read on 25 December 2026)

| Fact | Source |
|---|---|
| `os`, `cpu` and `libc` limit where a package is installed; `libc` counts only on Linux. An optional dependency that cannot be installed does not stop the install, and the program must handle that it is missing. `--omit=optional` leaves it out | [package.json](https://docs.npmjs.com/cli/v12/configuring-npm/package-json) |
| npm 12 blocks install scripts of dependencies unless the project allows them. So a download in `postinstall` would not run for most people | [npm install-scripts](https://docs.npmjs.com/cli/v12/commands/npm-install-scripts) |
| README and LICENSE are always packed, NOTICE is not. It has to be in `files` | [package.json](https://docs.npmjs.com/cli/v12/configuring-npm/package-json) |
| A name has at most 214 characters, is safe in a URL and has no capitals. A name without a scope must not be spelled like another package | [package.json](https://docs.npmjs.com/cli/v11/configuring-npm/package-json), [name guidelines](https://docs.npmjs.com/package-name-guidelines) |
| The organisation `postyframes` exists since 25 December 2026 and belongs to the owner, so nobody else can publish under `@postyframes` | the owner |
| An account or an organisation gives the scope with its name. An organisation for public packages is free | [scopes](https://docs.npmjs.com/about-scopes), [organisations](https://docs.npmjs.com/creating-an-organization) |
| Publishing needs two-factor authentication, or a token that may skip it | [2FA](https://docs.npmjs.com/requiring-2fa-for-package-publishing-and-settings-modification) |
| Trusted publishing works from GitHub's own runners with `id-token: write`, npm 11.5.1 and Node 22.14.0 or later. `repository.url` must match the repository. Provenance is made by itself for a public package from a public repository. A new trusted publisher must publish for the first time within 2 days. With a called workflow, the name of the calling file is checked | [trusted publishers](https://docs.npmjs.com/trusted-publishers) |
| `npm trust` needs npm 11.15.0, two-factor authentication and a package that already exists | [npm trust](https://docs.npmjs.com/cli/v11/commands/npm-trust) |
| `npm stage publish` puts a version up for approval; a maintainer approves it with two-factor authentication. npm recommends to allow a trusted publisher only this | [staged publishing](https://docs.npmjs.com/staged-publishing), [npm stage](https://docs.npmjs.com/cli/v11/commands/npm-stage) |
| Staging a package that is new makes a public placeholder `0.0.0-stage` | [staged publishing](https://docs.npmjs.com/staged-publishing) |
| The MCP registry takes an npm package only when `mcpName` in the published package is the name in `server.json`. It holds no programs, so the package has to be on npm first | [package types](https://github.com/modelcontextprotocol/registry/blob/main/docs/modelcontextprotocol-io/package-types.mdx), [quickstart](https://github.com/modelcontextprotocol/registry/blob/main/docs/modelcontextprotocol-io/quickstart.mdx) |
| A workflow started with `GITHUB_TOKEN` starts others only through `workflow_dispatch` and `repository_dispatch`. So `release.yml` starts `npm.yml` that way | [GitHub](https://docs.github.com/en/actions/using-workflows/triggering-a-workflow) |
| On Windows a signal sent with `kill` ends the child at once, and Ctrl-C reaches every program of the console window. So the starter sends no signals there | [child processes](https://nodejs.org/api/child_process.html), [signals](https://nodejs.org/api/process.html#signal-events) |

What others do, read from the registry: esbuild 0.28.2 and Biome 2.6.12 have one package per system in their own scope, tied by `optionalDependencies` with exact versions. Biome and SWC use `libc`. Codex 0.180.0 puts the systems into versions of one package (`0.180.0-linux-x64`).

Size: the npm pages named here give no limit for a package. Ours are 25 to 28 MB packed and 55 to 65 MB unpacked. `@biomejs/cli-win32-x64` 2.6.12 has 36 MB and 105 MB, Codex 0.180.0 for Linux has 163 MB and 436 MB.

Linux: the program of v0.9.33 needs glibc 2.35 or later, `libgcc_s` and `libfontconfig`. This was read from the file: it also names glibc 2.39, but only for two functions it can do without. Debian 12 has glibc [2.36](https://packages.debian.org/bookworm/libc6): the program works there (tried on GitHub with v0.9.33), but the system writes "weak version `GLIBC_2.39' not found" to stderr at every start. It does no harm. From v0.9.36 on `tools/linux.sh` builds the program on Debian 12, which ends it: a trial on GitHub started it there without a word and drew the same 21 pictures.

## Assumptions

- npm accepts the name `postyframes`. It answers 404 today, which proves only that nobody uses it.
- `npm stage publish` takes a path to a `.tgz` as `npm publish` does. Its help shows `<package-spec>`; it was not tried.

## First publish, by the owner

`npm trust` needs packages that exist, so the first version goes up by hand. It has no provenance; later ones do.

1. The organisation is there. The account needs two-factor authentication.
2. In a clone of the public repository, on the tag of the release (it must hold the folder `npm/`). Write the number of the release for VERSION:

```
gh release download vVERSION -R xhusnain/postyframes --dir ../pf-archives
node npm/fill.mjs --archives ../pf-archives --out ../pf-npm
node npm/test.mjs ../pf-npm
cd ../pf-npm
npm login
for p in darwin-arm64 darwin-x64 linux-x64 win32-x64; do npm publish ./postyframes-$p-VERSION.tgz --access public; done
npm publish ./postyframes-VERSION.tgz --access public
```

The program packages go first, so that nobody installs a starter without its program.

`server.json` names the npm package. Give it to the MCP registry only after this publish.

## After that, from GitHub

Not more than 2 days before the next release, with npm 11.15.0 or later:

```
for p in postyframes @postyframes/darwin-arm64 @postyframes/darwin-x64 @postyframes/linux-x64 @postyframes/win32-x64; do npm trust github $p --file npm.yml --repo xhusnain/postyframes --env npm --allow-stage-publish --yes; sleep 2; done
gh variable set NPM_PUBLISH --body yes -R xhusnain/postyframes
```

Every release then makes, tests and stages the five packages. The owner approves them on npmjs.com, the four program packages first. `gh variable set NPM_PUBLISH --body no -R xhusnain/postyframes` switches it off.

## In a Docker image

An image like `python:3.12-slim-bookworm` with Node:

```
RUN apt-get update && apt-get install -y --no-install-recommends nodejs npm ffmpeg libfontconfig1 ca-certificates && rm -rf /var/lib/apt/lists/*
COPY package.json package-lock.json ./
RUN npm ci --omit=dev
```

- `postyframes` stands in `dependencies`. `npm ci` brings the program; no `install.sh`, no `curl`, no Rust. Do not use `--omit=optional`.
- Still from the system: `ffmpeg` for sound, video clips, `.webm` and `.mov`; `libfontconfig1`; `ca-certificates` for downloads such as voices and `codec get`. Fonts for scripts that the four built-in fonts do not have, and for emoji.
- The image must be x64: on an Apple computer build with `--platform linux/amd64`. There is no program for Linux on ARM or for Alpine.
- The lock file must name all four program packages. When it does not, make it again without `node_modules`.
- A 3D film without a graphics chip is drawn by the processor. When the image holds `mesa-vulkan-drivers`, which `ffmpeg` brings when it is installed without `--no-install-recommends`, looking for the chip writes "XDG_RUNTIME_DIR is invalid or not set" to stderr up to v0.9.35. `ENV XDG_RUNTIME_DIR=/tmp` ends it.
- The folder of the film must be writable: `.postyframes` is made beside it.
- A server should start the program itself, without the starter: `spawn(require("postyframes").program(), [...])`.
