# How to write a PostyFrames film

A film is one HTML file with normal HTML and CSS. There is no JavaScript.

```html
<film width="1080" height="1920" fps="30">
  <style>
    film { background: #f6ead8; color: #2a1c14; --accent: #c8421f; font-family: "Bricolage Grotesque" }
    .in { position: absolute; left: 80px; width: 920px }
    .name { top: 110px; font-size: 54px; font-weight: 700; color: #a3361a }
    .note { font-family: "Instrument Serif"; font-style: italic; font-size: 84px }
  </style>
  <scene id="main" duration="5.6s">
    <p class="in name">Noon Kitchen</p>
    <h1 class="in" fit="2" style="top: 190px">Soup in ten minutes</h1>
    <p class="in note" at="1.4s" style="top: 610px">Tomato, basil, warm bread.</p>
    <h1 class="in" at="2.8s" style="top: 730px; font-size: 310px; line-height: 1; color: #c8421f; animation: pop 0.5s">$6</h1>
    <p class="in" at="4.2s" style="left: 520px; top: 860px; width: 480px; font-size: 76px; font-weight: 700">Order by 11.</p>
    <svg viewBox="0 0 400 300" style="position: absolute; left: 0px; top: 1060px; width: 1080px">
      <defs><linearGradient id="clay"><stop offset="0" stop-color="#fffaf0"/><stop offset="0.6" stop-color="#f3dfc3"/><stop offset="1" stop-color="#cfae86"/></linearGradient></defs>
      <let fill="ramp(t, 0.1, 2.6)" y="150 - 52*fill"/>
      <repeat n="3" as="i"><curve u="0 1" x="{150 + i*50} + 9*sin(u*6 + t*3)" y="80 - 62*u" fill="none" stroke="#2a1c14" stroke-width="5" stroke-linecap="round" opacity="{0.15 + 0.7*ramp(t, 1.6, 2.8)}"/></repeat>
      <ellipse cx="200" cy="278" rx="150" ry="14" fill="#2a1c14" opacity="0.16"/>
      <ellipse cx="200" cy="98" rx="150" ry="34" fill="#b98f63"/>
      <ellipse cx="200" cy="{y + 6}" rx="{112 + 30*fill}" ry="{20 + 9*fill}" fill="#d9481f"/>
      <ellipse cx="{170 + 5*sin(t)}" cy="{y + 2}" rx="{40 + 8*fill}" ry="8" fill="#f07a45"/>
      <g transform="translate({228 + 8*sin(t*0.9)} {y + 8}) rotate({12*sin(t)})" opacity="{ramp(t, 1.3, 1.8)}"><path d="M-24 0C-12 -12 12 -12 24 0C12 10 -12 10 -24 0Z" fill="#3f7d3a"/><path d="M-20 0H20" fill="none" stroke="#24561f" stroke-width="2"/></g>
      <path d="M50 98C50 132 350 132 350 98C350 200 290 268 200 268C110 268 50 200 50 98Z" fill="url(#clay)"/>
      <path d="M50 98C50 132 350 132 350 98" fill="none" stroke="#fffdf8" stroke-width="7" stroke-linecap="round"/>
      <path d="M74 150C84 196 112 228 146 244" fill="none" stroke="#fff" stroke-width="9" stroke-linecap="round" opacity="0.8"/>
    </svg>
  </scene>
  <scene id="end" duration="2.2s" enter="wipe 0.6s" style="background: #c8421f; color: #fff6e8; gap: 30px">
    <h1 fit="1" style="width: 100%; text-align: center; animation: rise 0.5s 0.3s both">Noon Kitchen</h1>
    <p class="note" fit="1" style="width: 90%; text-align: center; animation: rise 0.5s 0.5s both">Soup, then back to work.</p>
  </scene>
</film>
```

Notice: one price is far larger than the rest, the ground is plain, the bowl is drawn for this film and fills while the words arrive, and the close has a full picture to itself.

## The way to work

1. `postyframes style` lists three finished films. Read the one nearest to your job, `postyframes style bright`, `paper` or `poster`. Learn the sizes, the pace and how one scene turns into the next. Then make your own picture, palette and layout.
2. Plan each film in two or three lines, then write all the files in one command. Do not go film by film.
3. `postyframes look 1.html 2.html 3.html -o look.png` checks every frame and draws all films. Open the pictures it names. A red frame around a large picture marks a problem it found.
4. Write down everything that is wrong in all films, fix it in one command, and `look` again at the films you changed. Stop when the first frame, the drawings and the last frame are strong. Most films need two looks.
5. `postyframes render 1.html 2.html -o out` makes the videos. What `look` shows is what the video holds, so there is nothing to check afterwards. Only changed seconds are drawn again.

Fix every error. Think about a warning. One moment, large: `postyframes still film.html --at 3.2 -o a.png`. Exact positions: `postyframes facts film.html --at 2.5`. Proof that an edit changed nothing else: `postyframes diff old.html new.html`.

## Sizes

`fit="2"` on any text makes it as large as its box allows in at most 2 lines, and smaller when the scene is full. Use it for every headline, so you never work out a size. Everything else: `px`, or `fu` (film unit): 1fu is 10.8 px at 1080×1920 and 7.3 px at 1080×1080 and 1920×1080. Supporting text is 48 px or more on a tall film.

## Parts

One line of code, already drawn and moving. Use them anywhere in a scene:

```html
<bars data="Germany: 5,900 | Spain: 3,100"/>             bars that grow and count. look="columns" stands them up
<levels data="10 min: 90 litres | 5 min: 45 litres"/>    glasses that fill, to compare amounts
<ring value="72%" label="came back"/>                    a ring that fills while its number counts
<trend data="Jan: 3 | Feb: 5 | Mar: 9"/>                 a line that draws itself to its last value
<crowd icon="user" n="20" lit="14"/>                     a grid of icons, some light up one by one
<steps items="Pick | Pay | Eat" each="1.2s"/>            rows that light up in turn
<ticks items="Fast | Free" each="0.6s"/>                 a checklist whose ticks draw themselves
<reorder items="Train: 14:00 | Run: 9:00" sort="2s"/>    a messy pile that sorts itself by its values
<chat items="them: Open today? | me: Yes!" each="1.2s"/>
<price from="$12" to="$9"/>                              the old price is struck out, the new one lands
<stars n="5"/>                                           stars that fill in turn
<week on="Tue Thu"/>                                     a week whose days light up
<funnel data="Clicks: 408 | Trials: 10 | Paid: 3"/>      layers that light up from many to few
<dial value="90" unit="days" label="it counts for"/>     a round scale that lights up step by step. names="Jan | Feb" labels up to 12
<share value="30%" n="12"/>                              a row of columns, and the same part of each is yours
<goal to="$50" label="Your balance"/>                    a card whose total fills, then turns into the accent
<swarm n="120" bad="20" out="2s" icon="person"/>         a crowd around an empty middle for words; the bad ones (--bad) fly out
<phone> your HTML </phone>  <browser title="harbor.app"> your HTML </browser>
<row> left side <next/> right side </row>                side by side in a wide film, stacked in a tall one
<backdrop look="rays"/>                                  slow ground for a film of words only. Not behind a drawing
<ending name="Harbor" line="Update today." icon="anchor"/>
```

All take `at="1.2s"` and `style`, where `font-size` makes the whole part bigger or smaller. Colours come from variables on the film or a scene: `--accent`, `--on` (text on the accent), `--card`, `--card-ink`, `--soft`, `--bar`, `--round`.

Change a part with its variables, `style` and `look`. Use a part for a plain fact, and draw the one thing the film is about yourself.

## Scenes

`duration` is required. `enter`: `cut` (default), `fade 0.4s`, `push 0.5s`, `lift 0.5s`, `wipe 0.6s`, `zoom 0.6s`, `open 0.5s` (a growing circle). Two scenes overlap during the change, so the film gets that much shorter. A scene is a centred column with a gap and side padding. Animation times start at the beginning of the scene.

**Carry an object over.** Give an element of one scene and an element of the next the same `join="jar"`, and cut between them. The second one starts exactly where the first one was, at its size, and travels to its own place in 0.65 s. This is the best change there is: the thing stays, everything around it is new. Draw it in its last state of the scene before.

## Movement

`animation: name duration [easing] [delay]`. Animated: `opacity`, `transform`, `color`, `background-color`, `filter: blur()`, `clip-path`, `draw`.

- Built in: `fade`, `rise`, `drop`, `pop`, `from-left`, `from-right`, `grow` (scaleY), `stretch` (scaleX), `zoom` (slow), `reveal` (from behind a line), `focus`, `wipe`, `wipe-up`, `open` (a growing circle), `draw` (svg lines), `float`, `pulse`, `leave`. Easings: `soft`, `snap`, `spring` and the CSS ones.
- Several on one element add up: `pop 0.5s, zoom 4s linear`. Enter and exit: `rise 0.6s, leave 0.4s 2.5s`.
- `at="1.2s"` starts an element at that time, with `rise` when it has no animation. Your own `@keyframes` work. Add `both` when there is a delay.
- `until="2.4s"`: it is gone at that time. So one line with `until="2.4s"` and the next with `at="2.4s"` change places cleanly.
- `split="words"` or `"letters"` plays it on each in turn, `stagger="0.08s"` sets the gap. `count-from="0" count-duration="1.5s"` counts up to the number in the text, starting when the element enters. `count-ease="linear"` counts evenly.
- A card, phone or picture can tilt in depth: `transform: rotateY(-25deg) rotateX(10deg)`, also in `@keyframes`, up to 80deg.
- Motion blur is automatic.

## Drawings

- Over 2,100 line icons: `<icon name="mic" style="width: 60fu; color: #ee5230; animation: draw 0.8s"/>`, with `fill`, `stroke-width` and `stagger`. Find names with `postyframes icons mic clock bag`.
- `<svg viewBox>` with path, circle, ellipse, rect, line, polyline, polygon, g, and gradients in `<defs>` (`fill="url(#id)"`). Repeat one thing with `<use href="#id" x="40"/>`.
- Any shape or `<g>` can have its own `animation` and `at`. It turns around its own centre unless you set `transform-origin` in viewBox units. Lengths in it are viewBox units.
- Numbers in a shape can be formulas: see below.
- Words in a drawing: `<text x="50" y="20" text-anchor="middle" font-size="9">8 am</text>`. Its x, y and words take formulas: `<text ...>{round(100*p)}%</text>`, `${n:,}` for 12,400 and `{n:,.2}` for 12.50. So a number and its bar follow the same value.
- Liquid that rises or falls inside any shape, with a moving surface: `<path d="..." fill="#fff" level="0% 70%" liquid="#6b3a1e" at="0.5s" level-time="3s"/>`.
- `<lottie src="party.json" loop style="width: 60fu"/>` plays a Lottie file (`speed`, `start`). Text layers, pictures, 3D and expressions inside it give an error.
- `<img src="photo.jpg">` and `<video src="clip.mp4">` (`skip`, `start`, `speed`, `loop`, `volume`) are local files.

## Things that move together

Inside `<svg>`, any number of a shape, its `transform`, `opacity` and `stroke-width` can be a formula in `{ }`. `t` is the time in the scene in seconds. Use this to show how something works: one value drives everything.

```html
<svg viewBox="0 0 800 800">
  <let lift="300 * ramp(t, 0.5, 2.5)" turn="t * 90"/>
  <rect x="250" y="{600 - lift}" width="300" height="60" fill="#e4572e"/>
  <g transform="translate(400 200) rotate({turn})"> a wheel </g>
  <repeat n="12" as="i">
    <circle cx="{100 + i*50}" cy="{700 - 20*sin(t*3 + i)}" r="9" opacity="{t > i*0.1 ? 1 : 0.2}"/>
  </repeat>
  <curve u="0 1" x="800*u" y="400 + 30*sin(u*12 + t*2)" fill="none" stroke="#1d1a16" stroke-width="6"/>
  <path d="M0 0H90V90H0Z" morph="M45 0L90 90H0Z" at="1s" each="1.2s"/>
</svg>
```

- `<let>` names a value for everything after it. `<repeat>` copies its content, also outside `<svg>`, and the counter works everywhere in it: `style="animation: pop 0.4s {i*0.1}s both"`, `{i+1}`. So you never need a script to write a film.
- `<curve>` draws a line through x and y while `u` runs (`close` makes it a shape). `morph` changes a path into the next one, several split by `|`.
- `ramp(t, 1, 3)` goes softly from 0 to 1 between second 1 and 3, `line` evenly, `hit` with a bounce. Also `mix(a, b, p)`, `clamp(x, low, high)`, `min`, `max`, `abs`, `sin`, `cos`, `sqrt`, `floor`, `round`, `random(i)`, `+ - * / % ^`, `< > == && ||`, `a ? b : c`.

## Sound

```html
<film width="1080" height="1920" fps="30" voice="af_heart">
  <audio src="music.mp3" volume="0.3" loop fade-out="2s"/>
  <scene id="offer" duration="voice">
    <voice>Order ahead, and skip the line.</voice>
    <h1 fit="2" at="order ahead" sound="pop">Order ahead</h1>
  </scene>
</film>
```

`duration="voice"` makes the scene as long as the speech, and `at="words"` starts something when they are said, also on parts, and `until="words"` ends it. `<h1 split="voice">Order ahead</h1>` shows each word at the moment the voice says it. Use it for every main line of a film with a voice. Speakers: `af_heart`, `af_bella`, `am_michael`, `am_fenrir`, `bf_emma`, `bm_george`. Your own recording: `<voice src="me.wav" words="me.json">` with `{"words": [["Order", 0.0, 0.3]], "length": 2.4}`. Effects: `sound="pop"` on an element or `<sound name="whoosh" start="0.2s"/>`: `pop`, `tick`, `click`, `whoosh`, `swell`, `hit`, `ding`. Loudness is set by itself.

Captions: `<captions/>` in a scene shows what its `<voice>` says, word by word. `look="box"` (default), `plain`, `karaoke` (the spoken word lights up), `word` (one big word at a time). For a recording or a talking video: `<captions src="talk.mp4"/>`, which listens to it. Correct names it mishears: `fix="in posty: Inposty | post frames: PostyFrames"`. `postyframes hear talk.mp4` prints the words.

## CSS that works

Flex, grid, `position`, `inset`, sizes, `margin`, `padding`, `gap`, `overflow: hidden`, `z-index`, `aspect-ratio`. `background` with colours and `linear-gradient` or `radial-gradient`, `background-clip: text`, solid `border`, `border-radius`, `box-shadow`, `opacity`, `filter: blur()` and `drop-shadow()`, `clip-path: inset()` and `circle()`. All text properties. Units `px % em rem vw vh vmin vmax fu`. `--name` and `var()`. No `calc()`.

Fonts inside: Inter (default), Bricolage Grotesque, Instrument Serif, JetBrains Mono. Others go in a `fonts` folder beside the film. `<film grain="2">` adds fine grain. `film { background: transparent }` with `-o film.webm` (web) or `film.mov` (editors) gives a see-through video to lay over other footage. Anything unknown gives an error with its line. Nothing is skipped silently.

`--size 1080x1080` on any command makes the same film in another shape. Use `fu` then, and `[data-shape="wide"] .card { ... }` (`tall`, `square`, `wide`).

## Good films

Before you write, answer in one line each: what is the one object of this film, what does each fact look like, and what is the last picture?

**Pictures, one after another**
- Give every idea its own full picture: one line of words and one drawing that shows it. 2 to 4 seconds each, then the next. Do not pile up facts until the frame is full.
- A short film has three to five pictures. They differ clearly: white, then a full ground in the accent, then white again; a drawing, then one giant number, then a drawing.
- Join them. Carry the object over (`join`), let a circle open (`enter="open 0.5s"`), or wipe. Never fade one slide into the next.
- A how-to, or a thing that changes, keeps one object through all pictures, with `join`. Between two pictures something about it has changed.
- Frame 0 is already a picture: the object and the first words are there at 0 s, without an entrance.

**Size and place**
- The line of words: 1 to 3 short lines at the top or in the middle, 120 to 190 px on a 1080 px wide film, tight (`letter-spacing: -0.04em`, `line-height: 1`). Colour the one word that matters.
- The drawing: 700 to 1,000 px wide, half of the frame or more, in the middle of what is left. If half of the height is empty, make the drawing larger.
- One giant thing in a film: a number or price of 400 px, alone on a full ground, with a drawing under it that grows with it.
- Labels are 56 px or more, nothing is under 48 px. Few of them.
- Leave half a line between two texts, and 60 px between a text and a drawing. Texts never cross each other or a drawing. Never squeeze a line in at the bottom.
- In a wide film the words stand on one side and the drawing on the other, each near half of the width. Show one line at a time there too, at 110 px or more: never a list of small lines that grows beside one fixed drawing.
- The numbered steps of a "how it works" are main lines, not captions: 88 px or more, right next to what they explain.

**Drawings**
- Draw the thing itself, in the way a poster would: flat, large, 10 to 60 shapes, two or three tones of each colour, with the small parts that make it real (a seam, a handle, a screw). Draw things as they are in life: the inside is inside, what lies behind is hidden, hands of a clock show the time you name.
- Show how it works, not only that it is there: things fall, fill, turn, sort, open, connect. The drawing does what the words say, at that moment. If it stands still while the words change, it is only decoration.
- An `<icon>` is for side marks. Each picture must show its own line.
- Something always moves, at least slowly. One movement leads.
- The ground is plain: one colour. No glow, rings, rays or dots behind a drawing, they make it look cheap.

**Words, numbers, time**
- Lines are short, like a person speaks. Words that arrive one by one (`split="words"`, stagger 0.12 s to 0.2 s) feel spoken.
- Reading time is 0.35 s plus 0.2 s a word, after the last word has arrived.
- A number that grows does so together with the drawing that shows it, from the same value.
- One typeface in two weights, or a second one for one small part. One accent colour for what matters.

**The close**
- It has a picture to itself for 2 s or more: the name very large, one line under it, maybe the mark or the object, in the middle with a lot of air. Everything else is gone. `ending` does this in one line.

Mark purely visual things with `decorative`, so `check` ignores them. Two films must not look alike: change the palette, the typeface, the layout and the order.
