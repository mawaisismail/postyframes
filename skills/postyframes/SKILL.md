---
name: postyframes
description: Make or change a short video with PostyFrames, which turns an HTML file into an MP4 on this computer, without a browser. Use when someone asks for a video, reel, animation or motion graphic made from code, a social clip for TikTok, Reels or Shorts, a product film, 3D product shot, logo animation, animated chart, explainer, year in numbers, captions or a voice-over on a video, an MP4 from HTML, or wants to edit a PostyFrames film. It does not generate footage of people or edit long recordings.
---

# PostyFrames

If `postyframes` is not found, use `~/.postyframes/bin/postyframes`. If that is missing too, ask the person whether you may install it: `curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | sh` (macOS, Linux). No administrator rights needed.

1. Run `postyframes guide` and read every part of it: about 5,900 words. Each part ends with the name of the next. Other web video tools work differently. Read one chapter more only when the film needs it: `guide 3d` (a 3D scene, about 3,800 words), `guide falls` (things that fall, bounce and stack), `guide causes` (one thing sets off the next, and promises `check` answers), `guide marks` (rings, arrows and labels on words and things), `guide sound` (voice, music, captions), `guide data` (many versions from a list, many languages), `guide js` (scripts, formulas that draw and JavaScript libraries), `guide machines` (several computers draw one film).
2. With a written brief: save it as `brief.md` and run `postyframes start brief.md`. It writes a first version of each film, with every word placed and timed. Edit that. Without a brief: run `postyframes style` and read the finished film nearest to the job.
3. Follow "The way to work" in the guide: write everything, `look`, fix everything in one edit, `look`, `render`.
4. `render` ends with the path of a sheet of the whole film. Look at it before you hand the film over, and say what is weak in it.

A long command says every 15 seconds how far it is. If your shell stops a `render`, run the same line again: it goes on from the finished seconds. A long answer is shortened, errors first, and names the file that holds all of it.

Never publish a film anywhere unless the person asks for that.
