# Two socks

A 14.4 s tall film made to be sent on: two socks go into the washing machine, one comes out, and the other one turns out to be on holiday. It ends on a postcard and one line that asks the viewer to send it to someone.

```
postyframes check film.html
postyframes render film.html -o film.mp4
postyframes render film.html -o film.mp4 --set "share=Send this / to your sister." --set sock=#2f7de1
```

What you can change, at the top of `film.html`: the five lines (`first`, `second`, `question`, `answer`, `share`; ` / ` breaks a line), the postcard (`card_one`, `card_two`, `signed`) and the colours (`wall`, `words`, `sock`, `stripes`). Keep each line short: two lines of about 12 letters fit best, three is the most (give that line `fit="3"` and a taller box). The postcard text shrinks to fit beside the stamp.

Music: "Pickled Pink" by Kevin MacLeod, CC0, see `pickled-pink.licence.txt`. The sound effects are made by PostyFrames from words.

## Make a film like this one

For an agent asked for a short film that people send to each other. Copying the socks is not the goal; copying how the film works is.

**The idea in four lines.** Pick an everyday thing with a small mystery that everybody knows, and give it a surprise answer:
1. The setup everybody knows, said in three words (`Two socks go in.`).
2. The problem (`One comes out.`).
3. The question the viewer already asks (`And the other one?`).
4. The surprise answer, shown more than said (`It's doing just fine.`, and we see it on a beach).
5. The line that makes people send it, naming who to send it to (`Send this to your other sock.`). This line is the point of the film; the rest leads to it.

Other mysteries that work: the lid of the plastic box, the pen that walks off, the last biscuit, the charger cable, the left earbud, the umbrella left on the train.

**The shape in time** (14.4 s at 30 fps): setup 0 to 2.4 s, problem 2.4 to 5.4 s, question 5.4 to 7.8 s, answer 7.8 to 10.8 s, the share line and a held close 10.8 to 14.4 s. The close holds still enough to read for at least 3 s. For another length, scale every time in `at` and `END` by the same factor. The song in this folder is 15.6 s long; for a longer film take another one with `postyframes music`.

**The first seconds.** The setup must already move: the hero acts (looks, bounces, reacts), not only the things around it. A still room with one small motion loses the viewer before the problem comes.

**How it is made.** A skeleton of the parts, the way `film.html` builds them:

```html
<film width="1080" height="1920" fps="30" feel="playful" for="reels">
  <script>
  const story = { first: "{{first | Two socks / go in.}}" };
  </script>
  <audio src="song.mp3" volume="0.3" fade-out="1.2s"/>
  <script>
  const at = [0, 2.4, 5.4, 7.8, 10.8], END = 14.4, Y = 4400;
  function hero(face) { }
  function placeA(t) { }
  function placeB(t) { }
  function world(t) {
    const cam = Y * ease((t - at[2]) / (at[3] - at[2]));
    return `<g transform="translate(0 ${-cam})">${placeA(t)}${placeB(t)}</g>`;
  }
  const say = `<p class="say" fit="2" until="2.4s">Two socks<br/>go in.</p><p class="say" fit="2" at="2.65s" split="words">One<br/>comes out.</p>`;
  emit(`<scene duration="${END}s"><svg viewBox="0 0 1080 1920"><draw js="world"/></svg>${say}<sound make="water plop" at="1.9s"/></scene>`);
  </script>
</film>
```

`placeA` is drawn at y 0, `placeB` further down at y `Y`, and `cam` moves the whole drawing up so the camera seems to travel down between them. The words are HTML on top of the drawing, each line shown from `at` to `until`. Values in `{{name | default}}` can be changed with `--set name=...` without touching the code.
- One world, one camera. Every place is part of one long drawing and the camera travels between them (the drain pipe takes us from the machine down to the beach). No hard cuts: the travel is the joke.
- Everything is drawn by one function of time: `<svg><draw js="world"/></svg>`, with small helpers (`put`, `box`, `dot`, `line`, `shape`) and one function per character (`sock(look, face)`) that takes colours and a face: where the eyes look, a blink, surprise, sad, sunglasses.
- The characters act: they look around, blink, squash when they land and spring back (`boing`), and their face changes with the story. Something moves from the very first frame.
- Words: two lines at most, large, in the top third, `fit="2"`, one line per beat, each word coming in with `split="words"`.
- Keep the word area (about y 270 to 640 in a tall film) free of drawings while words stand there, also during the travel. In a dark place, switch the words to a light colour. Don't add an outline around the letters to save a busy spot: move the drawing instead.
- During the travel a line of words stays up or the next one comes in; never more than 1 s with no words.
- Few flat colours (four or five for the world, one for the words), and one colour that belongs to the hero.
- Sound: one CC0 song at volume 0.3, and a `<sound make="...">` for every action that matters (water, a plop, the landing, a whoosh for the travel, the stamp). Describe a sound as a thing doing something, like "plastic lid lands on tile, close". Then run `postyframes sounds film.html` to see which sound each line became and `postyframes hear film.html` to measure whether each one can be heard over the song, also on a phone.

**Steps.**
1. Write the five lines first and read them aloud: each under about 12 letters a line, and the last one names who to send it to.
2. Copy this folder. Change the values at the top, then replace the drawing: `sock` becomes your character, `laundry`, `pipe` and `beach` become your places, `at` keeps the beat times.
3. `postyframes check film.html` until it shows 0 errors and 0 warnings. Open the sheet it prints, then `postyframes still film.html --at <t>` at every beat and at the close.
4. `postyframes sounds film.html` and `postyframes hear film.html`, and fix what they name.
5. `postyframes render film.html -o film.mp4`, then look at frames across the whole film (the first second, every beat, every travel, the close) before anyone sees it.

**A prompt that makes one**, to give to an agent with PostyFrames installed:

> Make a 15-second tall film (1080x1920) that people send to friends, in the way of `templates/two-socks` (read its README first). The thing: a plastic food box whose lid always goes missing. The surprise: the lid is having a great time somewhere else. End on the line "Send this to whoever has your lid." (three short lines). Draw everything yourself, one world with a travelling camera, a CC0 song and sound effects made from words. Check until there are 0 warnings, look at the frames, then render.
