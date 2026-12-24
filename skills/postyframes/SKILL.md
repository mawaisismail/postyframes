---
name: postyframes
description: Make or change a short video with PostyFrames, which turns an HTML file into an MP4 on this computer, without a browser. Use when someone asks for a video, reel, animation or motion graphic made from code, a social clip for TikTok, Reels or Shorts, a product film, 3D product shot, logo animation, animated chart, explainer, year in numbers, captions or a voice-over on a video, an MP4 from HTML, or wants to edit a PostyFrames film. It does not generate footage of people or edit long recordings.
---

# PostyFrames

If `postyframes` is not found, use `$PF_HOME/postyframes` (when `PF_HOME` is set), then `~/.postyframes/bin/postyframes`. If that is missing too, ask the person whether you may install it: `curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | sh` (macOS, Linux). No administrator rights needed.

1. Run `postyframes guide` and read it: about 2,800 words, enough for a good flat film. Other web video tools work differently. For a 3D scene read `guide 3d` too (about 1,700 words). More only when the film needs it: `guide 2` (every scene change, camera, movement, drawings, formulas), `guide work` (every question you can ask about a film), `guide falls` (things that fall, bounce and stack), `guide causes` (one thing sets off the next, and promises `check` answers), `guide marks` (rings, arrows and labels on words and things), `guide sound` (voice, music, captions), `guide data` (many versions from a list, many languages), `guide js` (scripts, formulas that draw and JavaScript libraries), `guide machines` (several computers draw one film).
2. With a written brief: save it as `brief.md` and run `postyframes start brief.md`. It writes a first version of each film, with every word placed and timed. Edit that. Without a brief: run `postyframes style` and read the finished film nearest to the job.
3. Follow "The way to work" in the guide: write everything, `look`, fix everything in one edit, `look`, `render`.
4. `render` ends with the path of a sheet of the whole film. Look at it before you hand the film over, and say what is weak in it.

A long command says every 15 seconds how far it is. If your shell stops a `render`, run the same line again: it goes on from the finished seconds. A long answer is shortened, errors first, and names the file that holds all of it.

Never publish a film anywhere unless the person asks for that.
