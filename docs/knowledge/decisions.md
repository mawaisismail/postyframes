# Decisions

Dates are 2026. "Turned down" lists what was considered and not taken.

## Product

| When | Decided | Why | Turned down |
|---|---|---|---|
| from the start | One HTML file is one film; no browser draws it | An agent writes what it knows, and the engine can answer questions about the film in words | A browser capturing screenshots |
| 21 Dec | Improve what the engine does by itself, not what the maker must choose to do | Six re-tests in a row: new warnings and ready parts that the maker had to use did not raise blind marks | More optional parts and longer guide advice as the main lever |
| 21 Dec | Compare on quality and speed; the token use of the maker is recorded, not a target | What the user sees is the film and the wait | Trimming the guide at the cost of film quality |
| 21 Dec | Write silent H.264 with Cisco's OpenH264 binary, fetched on request, when ffmpeg is missing | Video out without ffmpeg | Compiling an H.264 encoder into the program (licensing) |
| 25 Dec | An npm package: a small starter plus one package per system, no install script | npm 12 blocks dependency install scripts; fewer things to trust | Downloading the program in a postinstall step |
| 25 Dec | No secrets about the project: plans, lessons and research are public | Other agents can help without repeating our work | Keeping notes private |

## Checks and warnings

A new warning is added only when it follows the judges' marks or finds real faults without false alarms. Tried and not added: see [tried-and-dropped.md](tried-and-dropped.md).

## 3D and assets

| When | Decided | Why | Turned down |
|---|---|---|---|
| 25 Dec | A set of 795 low-poly objects left the offer; films that already use it keep working | It did not fit the look wanted | Keeping it beside the other object sets |
| 25 Dec | Microsoft Rocketbox people are not shipped | To us the faces look photographed, and we found no statement that the persons agreed; a file licence does not answer that. Child figures are excluded altogether | Shipping them on the MIT licence alone |

## Sound and voices

| When | Decided | Why | Turned down |
|---|---|---|---|
| v0.9.27 | Voices of real people were removed; other languages use invented voices | Consent and licence | Keeping them until asked. The origin of the English voices is not documented voice by voice |
| v0.9.33 | Music says what is known of its licence; drafts made by `start` use only the 12 of 29 pieces proven CC0 | The source site claimed CC0 for all; for 17 we could not prove it | Trusting the claim of a mirror or a collection site |

## Films from web pages

| When | Decided | Why | Turned down |
|---|---|---|---|
| 24, 25 Dec | A change to the web draft joins only after a blind test on real pages it was not tuned on | Our own marks on our own test pages said "better"; real pages said worse | Judging by our own pages and scores |
| 25 Dec | No second picture beside a claim | Helps 3 of 45 pages, risks a wrong picture | Building it for the few |
| 25 Dec | The close keeps the older choice | The new close repeated the opening photo and lost blind | Shipping it with the other gains |

## Performance

| When | Decided | Why | Turned down |
|---|---|---|---|
| 25 Dec | The encoder stays at x264 veryfast, CRF 16, sliced, 3 threads | A setting with less processor time made whole films slower | See [memory-and-speed.md](memory-and-speed.md) |
| 25 Dec | No shader archive file is written on the user's machine | Apple's header advises against it for shipped programs | Caching compiled shaders there |

## Releases and working together

| When | Decided | Why | Turned down |
|---|---|---|---|
| 25 Dec | Co-maintainers; a change goes into `main` through a pull request, with green tests, after somebody from the other side read it | The project must not depend on one session | One maintainer alone |
| 25 Dec | From v0.9.37 on, one named release a week, with repairs in between | 64 releases in the first week, more than anybody can follow | A release for every change |
| 25 Dec | Cutting out a person: Longpipe `xl` run with rten, as a small program of its own with its own release | It keeps the main program small and in pure Rust ([#111](https://github.com/xhusnain/postyframes/issues/111), [#168](https://github.com/xhusnain/postyframes/pull/168)) | The model runner inside the main program |
