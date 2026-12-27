# What we know

Notes from building PostyFrames, rewritten for anyone who works on it or on something like it. State: 27 December 2026. Versions move fast; check a claim against the current code before you rely on it.

| Page | Read it when you want to know |
|---|---|
| [decisions.md](decisions.md) | What was decided, when, why, and what was turned down |
| [tried-and-dropped.md](tried-and-dropped.md) | What did not work or lost a blind test, so you do not repeat it |
| [open-questions.md](open-questions.md) | What we would like you to find out |
| [3d-and-light.md](3d-and-light.md) | 3D scenes, materials, light, objects, asset licences, shaders, the graphics chip |
| [movement.md](movement.md) | Motion, holding a scene, exploded views, paths, physics, walking |
| [sound-and-voices.md](sound-and-voices.md) | Loudness, sync, effects, music licences, voices, hearing checks |
| [text-layout-languages.md](text-layout-languages.md) | Readable words, safe areas, captions, CJK, Arabic, Urdu, Hindi |
| [web-pages-and-footage.md](web-pages-and-footage.md) | A film from a web page, screen recordings, talking clips |
| [memory-and-speed.md](memory-and-speed.md) | Encoder, memory, determinism, how to time a change |
| [encode-on-the-chip.md](encode-on-the-chip.md) | Video encoding on the graphics chip: numbers, and why it was left out |
| [npm-and-agents.md](npm-and-agents.md) | How agents find and run the tool, host limits, npm and the MCP registry |
| [what-people-notice.md](what-people-notice.md) | What studies say people notice, where our numbers missed a fault, how to test with real people |
| [tests.md](tests.md) | How films are judged blind, how far the results reach, test traps |

## How to read the marks

- **Measured**: we ran it and counted. **Read**: seen in the source text. **Summary**: seen only in a search result or an automatic page summary; check it before building on it. **Opinion** or **guess**: ours, not tested.
- "Not found" means not in the pages we read. It is not proof of absence.
- Web pages were mostly read through a tool that summarises them. Quote no number outside without opening the source.
- Nothing here is legal advice.
