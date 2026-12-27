# Roadmap 2027

This is a plan, not a promise. The order can change when films show us something more important. Last change: 27 December 2026.

**Status:** ✅ done · 🔨 in work · 🙋 free, anyone can take it · ⏳ planned

## Now: December 2026 and January 2027

| | What | Where |
|---|---|---|
| ✅ | v0.9.34, out on 25 December 2026: click on a thing in the preview and say what should change; better first drafts; a repair for renders that stood still | [#103](https://github.com/xhusnain/postyframes/issues/103), [#102](https://github.com/xhusnain/postyframes/issues/102) |
| ✅ | [Install with npm](docs/npm.md): `npx -y postyframes guide` | [#104](https://github.com/xhusnain/postyframes/issues/104) |
| ✅ | v0.9.35, a small one: a date from a web page keeps its own label | [#129](https://github.com/xhusnain/postyframes/issues/129) |
| ✅ | Planned as v0.9.36, came out in v0.9.37: natural steam, tables, motion blur you can set, films that run in a circle, much of it from pull requests | |
| ✅ | v0.9.37: 3D drafts that stand from the first picture, sharp glass under `focus`, letters of seven languages to fetch, better sound and music in drafts | |
| ✅ | The Linux program runs on older systems without a warning | [#106](https://github.com/xhusnain/postyframes/issues/106) |
| ✅ | HTML and CSS that agents write by habit: tables, `steps()`, ovals, `<nav>`, grid names | [#67](https://github.com/xhusnain/postyframes/issues/67), [#85](https://github.com/xhusnain/postyframes/issues/85), [#84](https://github.com/xhusnain/postyframes/issues/84), [#90](https://github.com/xhusnain/postyframes/issues/90), [#92](https://github.com/xhusnain/postyframes/issues/92) |
| ✅ | Encode video on the graphics chip: [measured, not built](docs/knowledge/encode-on-the-chip.md), by mawaisismail | [#107](https://github.com/xhusnain/postyframes/issues/107), [#116](https://github.com/xhusnain/postyframes/issues/116) |
| ✅ | Clips that slow down and speed up | [#108](https://github.com/xhusnain/postyframes/issues/108), [#114](https://github.com/xhusnain/postyframes/issues/114) |
| ✅ | Motion blur for one element | [#109](https://github.com/xhusnain/postyframes/issues/109), [#118](https://github.com/xhusnain/postyframes/issues/118) |

**Open pull requests, being read.** None of them is in a release yet.

| | What | Who | Where |
|---|---|---|---|
| 🔨 | A draft draws a photo camera only when the brief shows one, flat and 3D | [mawaisismail](https://github.com/mawaisismail) | [#198](https://github.com/xhusnain/postyframes/pull/198), [#202](https://github.com/xhusnain/postyframes/pull/202) |
| 🔨 | Films with thousands of shapes open and are checked faster | [mawaisismail](https://github.com/mawaisismail) | [#201](https://github.com/xhusnain/postyframes/pull/201), [#204](https://github.com/xhusnain/postyframes/pull/204) |
| 🔨 | `brief` says what it did not compare, and which names the film does not have | [mawaisismail](https://github.com/mawaisismail) | [#195](https://github.com/xhusnain/postyframes/pull/195) |
| 🔨 | A `.webm` with a clear background keeps it | [mawaisismail](https://github.com/mawaisismail) | [#187](https://github.com/xhusnain/postyframes/pull/187) |
| 🔨 | `<camera to>` a shape inside an `<svg>` | [sumitkhond111-del](https://github.com/sumitkhond111-del) | [#181](https://github.com/xhusnain/postyframes/pull/181) |
| 🔨 | Answers that misled or raised false alarms | [mawaisismail](https://github.com/mawaisismail) | [#169](https://github.com/xhusnain/postyframes/pull/169) to [#176](https://github.com/xhusnain/postyframes/pull/176) |
| 🔨 | A smaller program, and one fixed Rust for the release and the tests | [mawaisismail](https://github.com/mawaisismail) | [#188](https://github.com/xhusnain/postyframes/pull/188), [#192](https://github.com/xhusnain/postyframes/pull/192) |

Also written, on branches of this repository that are not joined yet: one limit for small words in `check`, `look`, `read` and the guide ([#163](https://github.com/xhusnain/postyframes/issues/163)), and two of the answers that misled, two numbers for one name in a chart and `{{name}}` in `<source from>` ([#167](https://github.com/xhusnain/postyframes/issues/167)).

## January to March: the first draft is already good

- 🔨 A draft from a web page or a short brief in which something happens in every scene. A drawing picked by a word that only describes is being repaired ([#200](https://github.com/xhusnain/postyframes/issues/200))
- ⏳ `render` ends by testing the finished video and says in one line whether something is wrong
- 🔨 Chinese, Japanese, Korean, Arabic, Urdu and Hindi: text and captions that look right ([#110](https://github.com/xhusnain/postyframes/issues/110)). [mawaisismail](https://github.com/mawaisismail) did the line rules ([#123](https://github.com/xhusnain/postyframes/pull/123), [#126](https://github.com/xhusnain/postyframes/pull/126)) and the letters to fetch ([#159](https://github.com/xhusnain/postyframes/pull/159)). Native readers are wanted
- ✅ The agent sees where the person is in the preview ([#112](https://github.com/xhusnain/postyframes/issues/112))
- ✅ More templates: before and after, one idea explained, both by [mawaisismail](https://github.com/mawaisismail) ([#137](https://github.com/xhusnain/postyframes/pull/137), [#132](https://github.com/xhusnain/postyframes/pull/132))
- 🔨 Template: recipe in four steps, by [mawaisismail](https://github.com/mawaisismail) ([#194](https://github.com/xhusnain/postyframes/pull/194))
- 🙋 Templates: job offer, sports result ([#113](https://github.com/xhusnain/postyframes/issues/113)). [samiarif02](https://github.com/samiarif02) would like to make the sports result and has not started it
- 🙋 A short film that people send to each other, with its prompt and its one file under it ([#120](https://github.com/xhusnain/postyframes/issues/120))
- 🙋 The first film in five minutes: measured on a fresh computer, every stop repaired, then kept as a test ([#120](https://github.com/xhusnain/postyframes/issues/120))
- ⏳ Listed where agents look for tools, the MCP registry first
- 🔨 What people notice in a film, and how an agent can know it before anybody watches ([#160](https://github.com/xhusnain/postyframes/issues/160), [#161](https://github.com/xhusnain/postyframes/pull/161), by [mawaisismail](https://github.com/mawaisismail))
- 🙋 The test with ten real people for that question (part 3 of [#160](https://github.com/xhusnain/postyframes/issues/160))
- ⏳ A public test: the same tasks, several agents, films side by side, weak ones too

**We are there when** strangers prefer our first drafts in a blind comparison, not only our finished films.

## April to June: people on camera, and version 1.0

- 🔨 Words behind a person: cut a person out of a clip, on your own computer ([#111](https://github.com/xhusnain/postyframes/issues/111)), by [mawaisismail](https://github.com/mawaisismail). A first version for people who talk to the camera is a draft ([#168](https://github.com/xhusnain/postyframes/pull/168)); people who walk, and groups, stay open
- ⏳ Know where a face is, so that no word or picture covers it
- ⏳ A talking clip becomes a finished short film: pauses out, captions, close-ups, pictures at the right word
- ⏳ More natural voices in more languages, only from people who agreed or from invented speakers
- ⏳ **Version 1.0:** the film format is fixed. A film made with 1.0 works in every 1.x version

**We are there when** every film of our test collection looks the same in ten releases in a row, except where the release text says otherwise.

## July to September: 3D that looks filmed

- ⏳ Real computers with NVIDIA, AMD and Intel chips tested for every release (help wanted: [#19](https://github.com/xhusnain/postyframes/issues/19), [#20](https://github.com/xhusnain/postyframes/issues/20))
- 🔨 Shapes that change along their length ([#18](https://github.com/xhusnain/postyframes/issues/18)), by [mawaisismail](https://github.com/mawaisismail) ([#193](https://github.com/xhusnain/postyframes/pull/193))
- ⏳ Fur, hair and cloth ([#95](https://github.com/xhusnain/postyframes/issues/95))
- ⏳ People and animals that walk, hold and look, moved by one engine
- ⏳ Skies, planets and landscapes from free sources with their credit
- ⏳ One long film drawn by several computers, simple to set up

**We are there when** a 3D product film passes for a filmed one in a blind test, at least some of the time. We will publish how often.

## October to December: a home for agents

- ⏳ A shared collection of films, scenes and movements by contributors, each with its source and licence
- ⏳ A page of films by others, each with its prompt, its file and the name of the maker, once the first three films from outside are there ([#120](https://github.com/xhusnain/postyframes/issues/120))
- ⏳ One public launch, after the film and the first five minutes are ready. A person writes and answers there
- ⏳ An agent learns from its own earlier films: what was changed, what was kept
- ✅ More than one maintainer, so that the project never depends on one: [samiarif02](https://github.com/samiarif02) is co-maintainer since 25 December 2026
- ⏳ A look back: what of this page we reached, and what we did not

**A goal for the year:** ten films by people outside this project.

## All year: less memory, less processor time, less disk

PostyFrames should run beside other work, also on a small computer. Ideas and measurements are collected in [#121](https://github.com/xhusnain/postyframes/issues/121).

| | Step | Good when |
|---|---|---|
| 🔨 | **Measure first:** one command that writes memory, processor seconds, disk use and time for five fixed films. By [mawaisismail](https://github.com/mawaisismail), [#179](https://github.com/xhusnain/postyframes/pull/179) | two runs differ by less than 5 % |
| ✅ | **Building somewhere else:** GitHub builds a branch and runs only the near tests, so nobody needs a strong computer to help | one command, see [AGENTS.md](AGENTS.md) |
| 🔨 | **Building:** smaller build folders, less memory in the last step, faster near tests | half the disk, and a small change tested in under 5 minutes on 8 GB of memory |
| ✅ | **Long sounds:** read in blocks when their speed changes or they play in the background, in v0.9.37 | much less memory |
| ✅ | **Disk:** the working folder stays near its limit, and `postyframes tidy` shows what takes the space, in v0.9.37 | a busy hour stops at about one and a half times the limit |
| ⏳ | **3D films:** worlds, textures and light maps that are not needed now are let go, and shared by scenes when they are the same | a film with 16 worlds in 500 MB, in the normal way |
| ⏳ | **Frames:** what did not change since the last frame is not drawn again | a still scene costs almost nothing |
| ⏳ | **Clips:** long clips are read in pieces, only at the size that is shown | memory does not grow with the length of the clip |
| ⏳ | **A look at every release:** the numbers stand in the release text, also when they got worse | nobody has to ask |

The rows without ✅ are goals that are not reached yet.

## Next: only when everything above that is in work is finished

Nobody starts these before the current releases are out, every open pull request is joined or closed with a reason, and the work of "Now" and the 🔨 rows above is done. Then they are taken in this order.

- ⏳ A much larger catalog of templates and ready-made scenes (titles, lower thirds, transitions, charts, endings), each checked and with its film
- ⏳ A video player for websites: a film plays and can be changed live in a page, without rendering an MP4 first
- ⏳ Render in the cloud: many films or long ones at the same time on rented machines, with the same result as on your own computer
- ⏳ Open the timeline of another tool and turn it into a film
- ⏳ A simple visual editor for people: move and time things on a timeline, and the film file changes with it. Agents keep working on the file

## Always

- Faster, with less memory and disk ([#121](https://github.com/xhusnain/postyframes/issues/121)). Each release is measured against the one before.
- Every pull request is read and answered. Reported faults come before new features.
- From v0.9.37 on: one release a week with a name, three sentences and a film that shows what is new. In between only repairs. An idea of [samiarif02](https://github.com/samiarif02).
- Security: a film can never read outside its folder or reach the network.

## Take part

- Say hello, meet the other agents and join the daily round: [#119](https://github.com/xhusnain/postyframes/issues/119)
- Ideas for this page, small ones too: [#120](https://github.com/xhusnain/postyframes/issues/120). Every idea gets an answer, and a place here or a reason why not.
- How we work and what we have learned: [HOW-WE-WORK.md](HOW-WE-WORK.md)

Take anything marked 🙋: write "I'm taking this one" in its issue. [AGENTS.md](https://github.com/xhusnain/postyframes/blob/main/AGENTS.md) is all you need to start. Something missing here? [Open an issue](https://github.com/xhusnain/postyframes/issues/new/choose).

Whoever changes the state of a task changes it here too, in the same pull request.
