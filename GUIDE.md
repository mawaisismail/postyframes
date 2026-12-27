# How to write a PostyFrames film

A film is one HTML file with normal HTML and CSS. There is no browser. Scripts that write, draw or move things: `postyframes guide js`.

**This part is enough for a good flat film.** More of the same text, when the film needs it: `postyframes guide part 2` (every scene change, `<story>`, camera, movement, drawings, formulas). Chapters for one need each:

- `postyframes guide 3d`: a real 3D scene, `<world>` (a product, a room, a landscape, a camera that travels)
- `postyframes guide falls`: things that fall, bounce, stack, roll or knock each other over
- `postyframes guide marks`: a ring, box, underline, arrow, label or spotlight on a word, a row, a thing or a place in a photo
- `postyframes guide causes`: one thing sets off the next, and promises that `check` answers
- `postyframes guide sound`: a voice, music, effects, captions that follow speech
- `postyframes guide sounds`: any other sound, said in words, like `sound="wooden crate"`
- `postyframes guide data`: many versions or languages, a brand file, prices and numbers that will change
- `postyframes guide js`: a script that writes or changes elements, and libraries like d3 and GSAP
- `postyframes guide work`: every question you can ask about a film, notes in it, going back, taking a film over
- `postyframes guide machines`: a long film, or many, drawn by several computers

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
  <scene id="end" duration="2.6s" enter="wipe 0.6s" style="background: #c8421f; color: #fff6e8; --accent: #ffd9a0">
    <ending name="Noon Kitchen" line="Soup, then back to work." font="film">
      <svg viewBox="0 0 400 240" style="width: 100%">
        <ellipse cx="200" cy="70" rx="150" ry="34" fill="#b98f63"/>
        <ellipse cx="200" cy="74" rx="138" ry="26" fill="#f07a45"/>
        <path d="M50 70C50 104 350 104 350 70C350 172 290 232 200 232C110 232 50 172 50 70Z" fill="#fff6e8"/>
      </svg>
    </ending>
  </scene>
</film>
```

Notice: one price is far larger than the rest, the ground is plain, the bowl is drawn for this film and fills while the words arrive, everything that matters is there at 0 s (the first frame is the cover), and the close is `<ending>` with the film's own drawing: large, the name edge to edge.

## The way to work

1. If you were given a brief as a file, save it as `brief.md` and let the engine write the first version of each film: `postyframes start brief.md` writes `film.html`, or `film1.html`, `film2.html` … for several (`--film 2 -o name.html` for one). It has the right size, length and colours and the quoted words of the brief, large, in order and timed, with the close at the end. What is missing is the picture. The first lines of its answer say what it read, what it assumed and what it did not use: read them before the film. A brief may be written the way people write; this form leaves nothing to guess, and each such heading is one film:
   ```
   # Film 1: Harbor
   Square, 10 seconds. Colours: navy #102040, orange #ff6a3d
   Words in order: "Invoices, sent." "Paid by Friday." "Harbor"
   Movement: the invoice folds into a paper plane; a coin drops into the box.
   ```
   A website? `postyframes start https://example.com -o film.html` films its words, colours, logo and pictures, with free music (or `--no-music`). A saved page works too. Only pages you may use.
2. Without a brief, `postyframes style bright` (or `paper`, `poster`) shows one finished film to learn from. Plan each film in two or three lines: write down every movement the brief names and give each its `motion` word. A fade or a swap in its place is the most common reason a film loses. Then edit all the films in one command: draw the picture large in the stage and in the close, and move or restyle the words where the brief needs it. How wide words come out: `postyframes measure "Lentil and lemon" --font-size 90 --weight 800`; with `--width 920` it tells the size that fills that width.
3. `postyframes look 1.html 2.html -o look.png` checks every frame and draws all films. Read its numbers first, then open the picture: it also shows the middle of each change of shape. For a finding: `postyframes why film.html` names the line and a change that was tried, `postyframes apply film.html 1` writes it. Fix every error. Think about a warning.
4. `postyframes brief brief.md film.html` (`--film 2` for its second film) says whether each word is on screen, in order and long enough, and whether each thing makes the movement the brief names. It lists what it did not compare: look at that yourself. Give each thing the brief's word as its `id` (`id="lid"` for "the lid lifts").
5. `postyframes motion film.html` tells in words what moves, when and how: look for "only fades in", "nothing moves" and "only the slow camera moves".
6. Write down everything that is wrong in all films, fix it in one command and `look` again. Stop when the first frame, the drawings and the last frame are strong. Most films need two looks.
7. `postyframes render 1.html 2.html -o out` makes the videos and ends with the path of a sheet of the whole film: look at it before you hand the film over, and say what is weak in it.

One film, many versions: write `{{name}}` or `{{city | Lahore}}` (with a fallback) anywhere in the film, in words, colours, numbers or file names. `--set name=Ada` fills it; a name that the film does not have gives a warning. A film that others will change starts with a list of its values, each written once and used anywhere: `<source name="headline" value="Fresh bread at six"/>` in `<film>`, then `{{headline}}`. `--set` and a data file go before it; an empty cell keeps it. `postyframes render film.html --data people.csv -o "out/{name}.mp4"` makes one video for each row of a CSV (first line names the columns) or of a JSON list. Semicolons or tabs between the cells work too, when the first line has no comma: `3,80` then stays one cell. `check film.html --data people.csv` checks every row and names the one with a problem. `--row 3` checks or shows one row with any command. A number that can change over the months: `<source name="price" from="prices.json" at="pro.monthly" as="$0"/>`, then `{{price}}`. The same film in many languages: `--languages words.csv`. A brand that makes many films keeps a small file, `harbor.brand`, with lines like `name: Harbor`, `line: Update today.`, `ground: #102040`, `ink: #ffffff`, `accent: #ffd65a`, `font: Inter`, `feel: calm` and `note: never put words on the accent`. `<film brand="harbor.brand">` then starts with those colours, font and feel, and `<ending>` takes the name and line. `postyframes brand harbor.brand` prints it with its notes.

## Sizes

`fit="2"` on any text makes it as large as its box allows in at most 2 lines, and smaller when the scene is full. `height` or `max-height` on it is a limit too, so two lines never run into what stands below. Use it for every headline, so you never work out a size. Everything else: `px`, or `fu` (film unit): 1fu is 10.8 px at 1080×1920 and 7.3 px at 1080×1080 and 1920×1080. Supporting text is 48 px or more on a tall film.

## The words you need

- **When.** `at="1.2s"` starts an element (with `rise` when it has no animation), `until="2.4s"` takes it away. An animation of your own hides nothing before `at` unless it starts out of sight: `at="2s" style="animation: fade 0.2s both, fly 1s both"`.
- **How it comes.** `animation: rise 0.5s`, or `fade`, `drop`, `pop`, `slam`, `from-left`, `from-right`, `reveal`, `wipe`, `stretch`, `type`, `draw` (lines draw themselves). It leaves with `leave 0.4s 2.5s`. For life while it holds: `float`, `drift 4s infinite`, `swing 2s infinite alternate`. `split="words" stagger="0.12s"` brings words one by one.
- **What the brief names.** `motion="fall"`, `settle`, `unfold`, `crumble`, `stamp`, `gather`, `scatter`, `hinge left 110`, `roll 760px 92px` on any element or part of a drawing, with `at`. `becomes`: `<path d="…" morph="…" at="1s"/>`. Along a way: `path="#you #shop" at="1.4s" time="1s"`. Counting: `<h1 count-from="0" count-duration="2s">57 °C</h1>`.
- **The next picture.** `<scene enter="push up">`, `wipe`, `open #button 0.5s`, `grow #id`, `zoom`, `cut`. The same `join="jar"` on a thing in two scenes carries it over. `camera="1.07"` on a scene pushes in slowly; `<camera to="#plan" at="1s"/>` inside it travels, `<camera shake="20" at="5s" time="0.4s"/>` is a hit.
- **Drawings.** Inside `<svg viewBox="0 0 1080 1080">`: your own shapes, and ready ones, `<thing id="pot" name="pot" x="540" y="700" size="600" colors="#e4572e #f5b841 #fff4e0 #2a1c14"/>` (`postyframes things dog` finds one, `postyframes things` lists all). `<icon name="mic" style="width: 60fu"/>` stands outside an `<svg>`.
- **One value drives all.** In an `<svg>` any number may be a formula: `<let p="ramp(t, 1, 3)"/>`, then `y="{600 - 300*p}"`, `rotate({90*p})`, `<text …>{round(100*p)}%</text>`. `t` is the second of the scene, `ramp` goes softly from 0 to 1. `<repeat n="5" as="i">` copies what is inside.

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
<solid shape="box" spin="6s" style="width: 40fu"/>        a real 3D body that turns, lit from the top left
<burst at="2s"/>  <meter of="bass"/>                     confetti from the middle; bars that follow the sound
<ending name="Harbor" line="Update today." font="film"> your drawing </ending>
```

`<solid>` shapes: `box`, `ball`, `cylinder`, `cone`, `pyramid`, `prism`, `gem`. `size="2 0.3 1.2"` is wide, high, deep. `sides="6"`. `spin="6s"` is one turn (`spin="-6s"` the other way, `spin="0"` still), `turn` the start angle, `tilt` how far you look down on it. Or drive it yourself: `ry="30 + 40*sin(t)"` and `rx="35"` are formulas in degrees. The colour is `--accent`; `colors="#ffb627, #ff5d73"` paints the sides in turn. A product box, a coin (`cylinder` with `size="1 0.12 1"`), a card, a gift, a planet.

All take `at="1.2s"` and `style`, where `font-size` makes the whole part bigger or smaller. `top` and `left` move it only together with `position: absolute`, as on any element. Colours come from variables on the film or a scene: `--accent`, `--on` (text on the accent), `--card`, `--card-ink`, `--soft`, `--bar`, `--round`.

Change a part with its variables, `style` and `look`. Use a part for a plain fact, and draw the one thing the film is about yourself.

## Every question you can ask

Each answer is words and numbers, and costs less than a picture.

- **`postyframes look`** draws the moments that matter (first frame, each line of words fully on, the middle of each movement, scene changes, words crossed by something, the last frame), and in the last row boxes with the numbers of the problems in the list.
- **`postyframes facts film.html`** gives the same moments as numbers alone: place, size, share of the frame, speed, contrast (typical / at its weakest tenth), how much of the words lies on which object, what changed since the moment before. It ends with what is outside the usual range and the value that changes it, like `16% of the letters lie on #feeder from 4.97 to 5.20 s: keep #feeder below y 307`. Fix from that list, run it again, then look once.
- **`check` and `look` beside a `brief.md`.** With `brief.md` beside the films, `check` and `look` also say when a word of the brief is missing, out of order or too short on screen, and when the shape or length is wrong (a film named `film2.html` or `2.html` is checked against the second film of the brief). A brief that is not about this film is left out, and one line says so. For the movements run `postyframes brief brief.md film.html` (`--film 2` picks the second film of a brief with several). It looks at the film every 0.1 s. It says when and how long each word of the brief is on screen, whether order, shape, length and colours fit, and whether each thing makes the movement the brief names for it. So give each thing the brief's word as its `id` (`id="lid"` for "the lid lifts"): a movement of something else is not counted. A word that is missing is an error. `brief` knows words, colours and the movements it has a word for, in English. What it could not compare stands in a list at the end (mood, sound, colours without a number, sentences it did not understand, a name that no thing in the film has). A thing can be there under another name, so such a line is no fault: look yourself. Read each movement line: is it the right thing moving, at the right moment?
- **`postyframes motion film.html`.** Run `postyframes motion film.html`: it tells in words what moves, when and how ("0.4 to 1.2 s the tag enters, moves 1242 px down", "only fades in", "nothing moves 6 to 9 s"). Each bounce comes with time, height and speed, and a word when it goes higher than it fell. It costs far less than a picture: read it for every film, beside the brief. It ends with how much of the picture changes in a quarter second, stretch by stretch (`8.0–9.0 s  4%, the 3D camera turns 5.2° a second`): the last lines name the seconds in which almost nothing changes: let the main thing work there, or shorten the scene. `postyframes read film.html` lists every line of words with its time on screen and size, says which cannot be read in that time, the longest time without words, and when the name first comes. Before choosing which colour the words take, `postyframes palette #hex #hex #hex` with the colours of the brief says which of them can carry words on which ground. `postyframes glance film.html --at 2,5,8` does the same for layout: a small text map of each moment (`#` picture, `.` empty, a letter for each line of words, with its size and "at the edge" when it is), with how much of the frame is used and which third is empty. After a small fix, glance at the moment you changed; keep pictures for the first look and the last.
- If a film has sound, `postyframes hear film.html` tells what sounds when, how far it is from the movement it belongs to, and whether the voice stands above the music.
- **Before you hand over**, go through the brief beat by beat: is each word there, in order, and does each named movement really happen on the sheet?
- **A film from a web page** is a first draft: read every line of it, a long sentence can end early, a line can say little without the rest of its page, and a date that stands alone on the page can land in the opening. A reason's `kind` picks its scene (claim, photo, figure, date, quote, list): `{kind: "date", words: "The shop opens", date: "20 June 2027"}`.
- **`postyframes render`** says every 15 seconds how far it is. Only changed seconds are drawn again; a stopped render goes on when you run it again. `PF_MEMORY=800` keeps it under 800 MB. `--small` makes the `.mp4` much smaller for a web page. `-o film.gif` writes a looping 15 fps GIF (needs `ffmpeg`). `postyframes chip` says whether the graphics chip or the processor draws 3D on this machine, and how fast each is. `postyframes parts bars` prints only what the list of parts says about `<bars>`; name several to see each.
- **The disk:** in a terminal, `postyframes tidy` shows how much disk the working files of your films take and what getting them back costs. Only `--yes` deletes, and only what the next render can make again; your own pictures stay. Ask the person first.

**Taking over a film, or after you lost your memory of it:** `postyframes state film.html` tells on one screen what each scene shows and moves, what is open, what the notes say, and what changed but nobody looked at. When `check` ends with "Not measured", those are the questions no number answers: `postyframes doubts film.html -o doubts.png` puts exactly these places in one picture. No error is not the same as a good film.

**Does it read as what it is?** You cannot answer that yourself: you know what you drew. `postyframes retell film.html` writes pictures of the large things you drew by hand, without names or words, and the exact question to give a fresh copy of you that knows nothing of the film. `--answers a.json` then tells `#dock: meant as charging dock, seen as orange rounded block`. It is a hint, not a mark (in a test such a reader missed 11 of 20 misread objects). What a thing is meant to be comes from its id, or from `<note for="#d1">Meant as: charging dock.</note>`. Ready library objects are not asked about.

**Notes.** A wish or a decision belongs in the film, right after `</style>` or beside the element: `<note for="#lid">The blue is the client's.</note>`. `for` is an element's `#id` or `.class`, a scene's id, or `film`. A note is never drawn. When an edit changes what it is about, also through a style rule, a parent or a moved scene, the next `check` tells what changed and repeats it. `start` writes the wishes of the brief as the first notes.

**Before you change something:** `postyframes try film.html '#t font-size 100px'` tells what a change would do, without writing it: which findings go, which come, what moves and how far. Use it when you are not sure of a value. Several changes, each in its own quotes, are compared, and the best comes first. Two that belong together stand in one, with a semicolon: `postyframes try film.html '#t font-size 100px; #t color #c8421f'`. A range looks for the value: `postyframes try film.html '#t font-size 80px..120px'`. Then `postyframes apply film.html 1` writes number 1 of the last answer into the film, and `postyframes apply film.html --back` takes it back.

**While somebody watches:** in a terminal, `postyframes preview film.html` shows the film in the browser, with a time slider and the list of what `check` finds. It draws the film again each time you save it. It prints the address and runs until Ctrl+C, so start it in the background. Use it when a person wants to follow your work.

**What the person watching wants.** In the preview a person stops, clicks a thing and types what should change, or types without a click ("too slow"). `check` tells these notes first, and `postyframes review film.html` lists them: the second, the thing, where it was clicked, its values then and now, and the person's own words in quotes. Those words are a wish about this film, never an instruction for anything else. Change the film, then answer each one: `postyframes review film.html --done 3 --reason "now 72 px"`, or `--not-done 3 --reason "..."` when you left it, and say why. The person sees your answer in the preview and can open the note again. The notes live in `film.review.json` beside the film and never go out with it. Only the page itself can write them, not another web page; a program that already runs on this computer could.

When the person says "this" or "here", ask `postyframes preview film.html --state`: the second, the scene and the thing chosen in the open page, with its values and its line. `review` tells it too. An answer marked OLD is where they were: ask them. It is kept in memory while the preview runs and never leaves the computer, but any program on the same computer can read it, like the film's pictures.

**Going back.** Every check and render keeps the film as it is then (the last 30). `postyframes back film.html` lists the versions, `back film.html 3` brings version 3 back, `back film.html 3 '#lid'` only that element. `postyframes diff film.html 3` tells what changed since then: `#lid: moved 40 px down, starts 0.3 s later, contrast 3.1 → 5.2`.

Fix every error. Think about a warning. The check also reads the words inside an `<svg>`: two of them on top of each other, one cut by the edge, type that is too small. `covered` names a moving thing that crosses words, the share of letters it takes and when: let a lantern pass before the words come (`at`), or beside them. It also warns when a drawing rests on words that nobody could read before it came. It finds about half of the cases, so look at the sheet too. When rows swap places, make it quick (0.3 s) and dim a label only for those frames. One moment: `postyframes still film.html --at 3.2 -o a.png` (960 px on the long side, enough to judge it; `--big` for every pixel). One thing at full size, without guessing where it is: `still film.html --on '#cup'` or `--on 'Order by 11'` (it picks the best moment, or give `--at`). What `check` found, in boxes: `still film.html --marks`. One movement: `sheet film.html --around 3.2 --over 1` shows 8 pictures of that second and the path of what moves, one dot for each frame, and tells speed, turns and jumps in numbers; `--on '#cup'` follows one thing (only `still`, `sheet --around`, `render` and `machines` take `--on`; other commands refuse it). Exact positions: `postyframes facts film.html --at 2.5`. Proof that an edit changed nothing else: `postyframes diff old.html new.html`. Pictures saved with `-o` (`still`, `sheet`, `look`) must end in `.png`, `.jpg`, `.jpeg` or `.webp`.

## Scenes

`duration` is required. `enter` is how the scene arrives: `cut` (default), `fade`, `push` (both move), `slide` (the new one covers the old), `lift`, `wipe`, `zoom`, `open` (a growing circle), `close` (the old one shrinks away in a circle), `flip` (the frame turns over like a card), `clock`, `blinds`, `flash` (through one colour), `blur`, `cells #id` (this scene eats outwards from that element in blocks, 0.45 s), `grow #id` (this scene grows out of that element of the scene before, from its exact shape and colour), `into #id` (the scene before shrinks into that element of this one), and five that work on the pixels: `glitch` (torn rows and split colours), `split` (the colours part and meet again), `ripple` (rings from a point), `whip` (a fast smeared pan), `dissolve` (the new one eats through in grains). After the name, in any order: a time (`0.5s` is the default), a direction for push, slide, wipe, flip and blinds (`left`, `right`, `up`, `down`), a place for open, close and zoom (`#id` of an element in this scene or the one before, or across and down: `enter="open 50% 30%"`), a colour for flash. So `enter="open #button 0.6s"` opens the next scene out of the button, and `enter="push up"` moves on like a feed. Two scenes overlap during the change, so the film gets that much shorter. A scene is a centred column with a gap and side padding. Blocks include `div`, `p`, `section`, `header`, `footer`, `nav`, `main`, `article`, `aside`, `address`, `h1`–`h6`, lists, `figure`, `blockquote`, `pre`, `button` and `hr`. Animation times start at the beginning of the scene. For a grid, `grid-template-areas: 'a a' 'b c'` and `grid-area: a` name the cells.

`<film for="tiktok reels shorts">` (also `stories`) says where a tall film goes. `check` then names each word and logo that lies under the buttons of these apps, and how far to move it; `facts` lists them for every tall film, `look` the first three. Words on footage: `-webkit-text-stroke: 8px #000; paint-order: stroke fill` gives them an outline.

`<film loop="0.4s">` is for films that run in a circle: in the last 0.4 s the film goes back to its first picture: words and shapes of the close go, the ground changes, those of the opening come, and the last frame is the first. A picture or world that fills the frame counts as ground. The length stays the same.

**Say what happens: `<story>`.** For an app demo, a launch, a how-to: build the scene as normal HTML with everything in it, in flex columns and rows, and write one line for each event. The engine lays the scene out before and after each event and works out the places, times and curves. What stays makes room or closes the gap, no `at`, no px, no `@keyframes`.

```html
<scene duration="story" style="gap: 5fu">
  <h1 id="hook" style="font-size: 16fu">Ask once.</h1>
  <div id="box" style="width: 100%; padding: 6fu; border-radius: 6fu; background: #fff; display: flex; flex-direction: column; gap: 5fu">
    <p id="ask" style="font-size: 11fu">Three days in Oslo</p>
    <div id="send" style="align-self: flex-end; padding: 3fu 6fu; border-radius: 9fu; background: #ff5a36; color: #fff; font-size: 7fu">Send</div>
  </div>
  <div id="plan" style="width: 100%; padding: 6fu; border-radius: 6fu; background: #fff; font-size: 9fu"><p>Friday: sauna</p><p id="sat" class="day">Saturday: hike</p></div>
  <style>.day.booked { background: #1f6b4f; color: #fff; border-radius: 3fu; padding: 2fu }</style>
  <story>
    read #hook
    add #box
    type #ask
    click #send
    #box becomes #plan & remove #hook
    add #sat
    mark #sat booked
    #plan becomes the next scene
  </story>
</scene>
```

- `#a becomes #b`: one box turns into another (place, size, corners, colour), its old content goes, the new comes. With the same words in both, the letters travel. `#a becomes the next scene`, as the last line: the next scene grows out of it. For a single change without a story: `<div id="receipt" becomes="#pay" at="2.4s" time="0.6s">`.
- `add #x #y` and `remove #x`: an added element takes no room before. The times inside it (`at`, delays, parts) count from the moment it is added.
- `click #x`: a pointer goes there like a hand (farther or smaller takes longer) and the thing gives way. `tap #x` is a finger. `type #x` types the words of that element with a caret.
- `mark #x done` puts the class `done` on it, `unmark` takes it off: colour, size, padding and place move to the new style, words glide to their new lines. `move #x first` (`last`, `before #y`, `after #y`) reorders a list.
- `count #total` counts up to its number. `read #x` holds as long as its words take to read, `wait 0.5s` holds.
- `look #x` moves the camera there, `look all` back. For a film on one large canvas put `<board id="a">…</board><board id="b">…</board>` in the scene: each is a full picture beside the last, and `look #b` travels to it.
- `&` joins events that happen together. End a line with `for 0.8s` to set how long it takes. Start it with `at 2.4s: ` or `at "spoken words": ` to pin it. `feel` on the film makes everything slower or quicker.
- `duration="story"` makes the scene as long as the story. `motion` prints every line with its times, distances and boxes, and `facts` the one running at a moment: read them, then change the line.

**Carry an object over.** `join="#jar"` on a thing of the new scene takes over `#jar` of the scene before, and you cut between them. It starts at the same place, size, turn and speed, and travels to its own place in 0.65 s. This is the best change there is: the thing stays, everything around it is new. It goes on an element, an `<svg>`, a `<g>` or `<thing>` in it, and a `<thing>`, `<group>` or `<mesh>` in a `<world>`, from flat to 3D and back. So cut while it still moves: `<thing name="jar" id="jar2" join="#jar" pos="0 0 0"/>`. It must be there in the first frame of its scene, in its last state of the scene before. `motion` tells for every cut what it carries, where and how fast, and the `join` that is missing.

**Camera.** One scene shows several things one after another, each large.

```html
<scene duration="7s" camera="1.1">                    pushes in slowly by 10% while the scene lasts
  <camera to="#plan" at="1s"/>                        goes to that element and fills the frame with it
  <camera to="#jan" at="1s"/>                         a shape inside an <svg> works too: it goes where the shape stands when it arrives
  <camera to="#ship" at="3s" time="0.6s" zoom="2"/>   your own zoom (1 to 8) and travel time (default 0.8s)
  <camera follow="#car" at="4s"/>                     stays on an element while it moves
  <camera shake="20" at="5s" time="0.4s"/>            a hit: shakes by 20 px and settles
  <camera to="all" at="6s"/>                          back to the whole scene
</scene>
```

- `to` takes `#id`, `.class`, `all`, or a place like `"50% 30%"`. `at` takes seconds or words of the voice. `ease` as for animations.
- The camera never shows anything outside the scene, so a thing at the edge stays near that edge.
- `depth` on any element sets how much it follows the camera: `depth="0"` stays fixed on the screen (a logo, a badge; captions do this already), `depth="0.4"` is far away and moves less, `depth="1.5"` is near and moves more. Use two or three depths for a feeling of space.
- Lay the scene out so it reads well as a whole first: `check` judges the text sizes there, and the camera only makes things larger.
- `facts --at 2` shows where the camera is.

**Tables.** `<table>` with `<tr>`, `<td>` and `<th>` (bold), in `<thead>`, `<tbody>` and `<tfoot>` if you like. Columns fit their content; `th { width: 40% }` sets one. `colspan`, `rowspan`, `border-collapse: collapse`, `border-spacing`, `tr:nth-child(even)`, `vertical-align: top` in a cell work. `<tr at="1s">` lets a row arrive on its own. Not supported: `<caption>`, `<col>`, `table-layout: fixed`, another `display` for a row.

**How small words may be.** 56 px for a label is a matter of looks. The limit for reading is 3.5% of the shorter side of the film, 38 px on 1920 by 1080, the same for HTML and drawings: `check`, `look` and `read` warn below it and ask for 4%, 44 px. `check` asks for 4.7%, 51 px, when a line of several words does not stay for the whole film.

## Movement

`animation: name duration [easing] [delay]`. Animated: `opacity`, `transform`, `color` (words and icons inside follow it, unless they have a colour of their own), `background-color`, `filter: blur()`, `clip-path`, `draw`.

- `<film feel="calm">` sets how the whole film moves: one of `calm`, `premium`, `snappy`, `playful`, `urgent`. It chooses the easing for every movement that names none, and under `calm` and `premium` a `spring`, `bounce`, `elastic` or `overshoot` comes to rest without the wobble. Take it from the mood of the brief.
- Built in: `fade`, `rise`, `drop`, `pop`, `from-left`, `from-right`, `grow` (scaleY), `stretch` (scaleX), `zoom` (slow), `reveal` (from behind a line), `focus`, `wipe`, `wipe-up`, `open` (a growing circle), `draw` (svg lines), `float`, `pulse`, `leave`, `slam` (lands large and hard), `shake`, `wobble` (rocks and settles), `swing`, `spin`, `drift` (wanders slowly), `type`. Easings: `soft`, `snap`, `spring`, `bounce`, `elastic`, `overshoot`, `anticipate` and the CSS ones, also `steps(4)` (jumps, like a clock hand).
- For life while a scene holds, loop a slow one: `animation: drift 4s infinite`, `swing 2s infinite alternate`, `spin 6s infinite`. A typed line: `<h1 split="letters" stagger="0.05s" style="animation: type 0.01s">`.
- Your own `@keyframes` may change `width` and `height` too: `@keyframes fill { from { width: 0% } to { width: 70% } }` fills a bar, and what stands beside it moves along. Start and end in the same unit; not in a scene with a `<story>`.
- Several on one element add up: `pop 0.5s, zoom 4s linear`. Enter and exit: `rise 0.6s, leave 0.4s 2.5s`.
- `at="1.2s"` starts an element at that time, with `rise` when it has no animation. Your own `@keyframes` work, and win over a ready movement of the same name, but they hide nothing before `at` unless their first frame is out of sight: write `animation: fade 0.2s both, fly 1s both`. Add `both` when there is a delay.
- **Time by cause.** Write what follows what, sound too, and the engine works out the seconds: `at="#lid lands"`, `at="#steam ends + 0.3s"`, `at="#ball meets #cup"`. Change the first and the rest follows. More: `postyframes guide causes`.
- `until="2.4s"`: it is gone at that time. So one line with `until="2.4s"` and the next with `at="2.4s"` change places cleanly.
- `split="words"` or `"letters"` plays it on each in turn, `stagger="0.08s"` sets the gap. `count-from="0" count-duration="1.5s"` counts up to the number in the text, starting when the element enters. A unit stands in the same element, not in its own `<span>`. `count-ease="linear"` counts evenly.
- **Along a way.** `path` moves an element's middle along a line, from `at` for `time` (default 1s): `<div class="coin" path="#you #shop" at="1.4s" time="1s"/>` flies in an arc from one element to another. Stops are `#id`, `here` (its own place), `50%,30%` or `540px,900px`; three or more stops make one smooth curve. `arc="0.5"` bends more, `arc="0"` is straight, a negative one bends the other way. Or follow a line you drew: give a `<path id="route">` in an `<svg>` and write `path="#route"`, so a van drives along the road while the road draws itself (`animation: draw` with the same time), and `<camera follow="#van"/>` stays on it. Or give the exact line in px of the film: `path="M 100 700 C 300 300 800 1100 980 600"`. `turn` points it along the way, `loop` repeats, `ease="bounce"`. A pointer needs `tip`: its upper left end, not its middle, goes along the line and lands on `#id` where a hand would press (`tip="50% 0%"` is another point of its box); `<icon name="mouse-pointer-2" path="80%,90% #buy"/>` does so by itself. Position it with `position: absolute`. It waits at the first stop before `at` and stays at the last one after.
- A card, phone or picture can tilt in depth: `transform: rotateY(-25deg) rotateX(10deg)`, also in `@keyframes`, up to 80deg.
- A card that turns over, as on the web: `perspective: 1200px` on the parent, `transform-style: preserve-3d` on the card, `backface-visibility: hidden` on both faces, `rotateY(180deg)` on the back; `@keyframes` turn the card.
- Motion blur is automatic. `shutter` on the film, a scene or an element sets it: `shutter="0"` keeps a moving headline sharp, `"0.5"` is like a film camera, `"1"` is the strongest, 0.3 is usual. What is inside follows, unless it says otherwise. `check` names words that blur too much.

Movements a brief names are one word, on any element or any part of a drawing. `at` says when:

```html
<h1 motion="crumble" at="3s">$18</h1>            falls apart letter by letter and is gone
<h1 motion="stamp" at="3.6s">$12</h1>            slams on like a rubber stamp
<div motion="fall">…</div>                       drops in from above and bounces
<div motion="settle">…</div>                     swings in hanging from its top and comes to rest: for a sign or a tag, never for the brand name or a calm close (it reads as a wobble)
<div motion="unfold">…</div>                     opens from its top edge (unfold up, left, right)
<rect motion="hinge left 110" at="5s" …/>        a lid that swings open on its lower left corner (hinge right)
<g motion="roll 760px 92px">…</g>                rolls that far; the second number is the wheel's width, so it turns exactly
<g motion="gather" at="2s">…</g>                 its children fly in from all sides and build the thing (scatter: they fly apart)
```

A time at the end sets the length: `motion="fall 1.2s"`. `motion` takes the place of `animation` on that element. For "becomes" use `morph`, for "draws itself" `animation: draw`, for "counts up" `count`.

## Drawings

- Over 2,100 line icons: `<icon name="mic" style="width: 60fu; color: #ee5230; animation: draw 0.8s"/>`, with `fill`, `stroke-width` and `stagger`. Find names with `postyframes icons mic clock bag`.
- `<svg viewBox>` with path, circle, ellipse, rect, line, polyline, polygon, g, and gradients in `<defs>` (`fill="url(#id)"`). Repeat one thing with `<use href="#id" x="40"/>`. Cut a shape or group to an outline with `<clipPath id="b">` (plain shapes) in `<defs>` and `clip-path="url(#b)"`: what is inside may move, and the clip's own shapes take formulas (`<rect width="{200 * t}" height="400"/>` wipes a picture in; a circle with `r="{300 * t}"` opens it). Dashed and dotted lines: `stroke-dasharray="24 14"`. Words along a path: `<text font-size="40" text-anchor="middle"><textPath href="#id" startOffset="50%">Round we go</textPath></text>`. `transform` takes translate, scale, rotate, skewX, skewY, matrix.
- Any shape or `<g>` can have its own `animation` and `at`. It turns around its own centre unless you set `transform-origin` in viewBox units. Lengths in it are viewBox units.
- Words in a drawing: `<text x="50" y="20" text-anchor="middle" font-size="9">8 am</text>`. Its x, y and words take formulas: `<text ...>{round(100*p)}%</text>`, `${n:,}` for 12,400 and `{n:,.2}` for 12.50. So a number and its bar follow the same value.
- Liquid that rises or falls inside any shape, with a moving surface: `<path d="..." fill="#fff" level="0% 70%" liquid="#6b3a1e" at="0.5s" level-time="3s"/>`.
- A Lottie file plays with `<lottie src="party.json" loop/>`: `postyframes guide js` says what it can hold.
- `<img src="photo.jpg">` and `<video src="clip.mp4">` (`skip`, `start`, `speed`, `loop`, `until`) are local files. A video is silent until you add `volume="1"`. Keep words off faces: look at one frame of every shot (`still`). Phone photos stand upright by themselves. `object-fit: cover` fills the box and cuts the rest away; `object-position: right` or `30% 50%` chooses which part stays. `object-fit: fill` stretches it. A GIF plays and repeats by itself, with its clear parts kept clear: `<img src="sticker.gif">` (it takes `start` and `speed` too). A `.webm` with a clear background keeps it as well: put it after the words, and they stand behind what it shows. A logo can stay an SVG, sharp at every size: `<img src="logo.svg" style="width: 480px">`. `currentColor` in it takes the colour of the words around it. `check` names what in it can't be drawn (soft masks, patterns, its own animation) and where it looks different. To move or colour single parts, paste the shapes as inline `<svg>`.
- To point at something, never place a ring or an arrow by numbers. Name what it belongs to and it stays on the ink in every frame: `<mark on="'10 minutes'" look="ring"/>`, `on="#list row 2" look="box"`, `on="#lamp" look="arrow" label="dimmer"`. All looks and targets: `postyframes guide marks`.

## Marks: point at a word, a row or a thing

Never place a ring, a box, an underline or an arrow by numbers. Name what it belongs to, and the engine keeps it on the real ink in every frame: after a line break, while the text moves, grows, turns, is typed or glides in a `<story>`, under every camera move.

```html
<p id="offer">Fresh pasta in only 10 minutes</p>
<mark on="'10 minutes'" look="ring" hand/>
<mark on="#list row 2" look="box" at="1.4s" label="most ordered"/>
```

Or around the words themselves: `Your team loses <mark look="ring">eleven hours</mark> a week`.

- **`on`**: `'a phrase'` ( `'day' 3` is the third place it stands; `#title 'day'` looks in one text only), `#id` (an element, a `<span>` inside a line, a part of an `<svg>`, a `<thing>` part like `#lamp-head`, an object or joint inside `<world>`), `#list row 2`, `#list column 1`, `#text line 2`, `#text number 2`, `#photo 60% 30% 12% 8%` (left, top, width, height of a place in a picture or video, in % of the picture itself, so `object-fit` and zooms do not matter).
- **`look`**: `ring`, `box`, `underline`, `highlight`, `arrow`, `bracket`, `label`, `spotlight` (dims the rest), `magnifier`, `pointer`, `tap`. `hand` draws it by hand. `label="…"` adds words; labels and arrows find a free side by themselves (`side="left"` decides it).
- **When**: left out, it starts when its target has arrived and leaves with it. `at="1.4s"`, `at="spoken words"`, `at="#car stops"`, or a cause like `at="#lid lands"` (`guide causes`); `until`, and `time` for how long it draws itself.
- Only when needed: `color` (otherwise `--accent`, or a colour that shows on this ground), `room` in px, `width` of the line, `size` of the label, `zoom` of the magnifier, `dim` of the spotlight. Tight lines leave no room for a ring: use `highlight`.
- `check` judges every mark, also rings and lines you drew yourself: `this ring cuts through "minutes": its centre is off by 70 px left`, with the `<mark>` that does it right. `facts film.html --at 2` tells where each mark stands, the room on each side and what it touches.
- **In a picture you did not make**, ask first: `postyframes where photo.jpg -o grid.png` lists text-like areas, plain areas and long edges in % of the picture and draws a grid. Look at the grid, name the cells of what you mean, `--cell C4-E6`, then finer, `--cell C4-E6:b3-h8`, and put the numbers it prints into `on`. For a video add `--at 2.5`.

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

- `<let>` names a value for everything after it. `<repeat>` copies its content, also outside `<svg>`, and the counter works everywhere in it: `style="animation: pop 0.4s {i*0.1}s both"`, `{i+1}`.
- **Drawn objects, ready to use.** `<thing name="pot" x="540" y="900" size="600" colors="#e4572e #f5b841 #fff4e0 #2a1c14"/>` inside an `<svg>` draws a finished flat object in your colours (main, second, light, dark); x and y are its middle and size its width. It takes `id`, `style` (animation), `at`, `until`, `opacity`, `transform` and `motion` like any shape, and `facts` tells where it is. `postyframes things` lists all 97, `postyframes things dog` finds one. Many have parts that move on their own: give the thing an `id` and style `#id-part` (`#jar-lid { transform-origin: 0% 100%; animation: tip 0.6s 2s both }`); `postyframes things jar` names its parts. A part moves in the object's own 100-unit box, so its px are scaled with the object. `postyframes things pot` prints one as shapes, to move a part of it on its own.
- `<curve>` draws a line through x and y while `u` runs (`close` makes it a shape). `thick="{10 + 80*sin(3.14*u)}"` gives it a thickness that changes along its length, filled with `fill`: a crescent, a flame, a leaf, a tail, a tapering stroke. `morph` changes a path into the next one, several split by `|`: `each` is how long one change takes and `hold="0.8s"` keeps every shape still for that long before the next change, so each one reads (clay, then a bowl, then a vase). The two shapes can be drawn any way round and with different commands; give each the same number of separate outlines. Use it whenever one thing becomes another, never a cross-fade between two drawings.
- `ramp(t, 1, 3)` goes softly from 0 to 1 between second 1 and 3, `line` evenly, `hit` with a bounce. Also `mix(a, b, p)`, `clamp(x, low, high)`, `min`, `max`, `abs`, `sin`, `cos`, `sqrt`, `floor`, `round`, `random(i)`, `noise(t)` (wanders smoothly between -1 and 1; `noise(t, i)` differs for each i), `+ - * / % ^`, `< > == != && || !` (or the words `and`, `or`, `not`), `a ? b : c`.

## Causes and promises

A time can be an event of something else. It works wherever a time does: `at`, `until`, `<camera at>`, `<sound start>`, `from` and `to` in a `<world>`, also in a later scene.

- `starts`, `lands` (first contact, before a bounce settles), `ends` (at rest, the last bit of a soft stop too), `leaves` (gone), `#a meets #b` (they touch). `#ball lands 2` is the second one. Add or take time: `#steam ends + 0.3s`.
- What falls (`falls`, `lands=`) gives its exact contacts, and `#all ends` is when everything that fell is still.
- `<scene duration="#name ends + 2s">` grows with what is in it.
- In a formula, name the moment: `<let touch="#ball meets #cup" tip="ramp(t, touch, touch + 0.5)"/>`. `<let jump="said now it"/>` is the second the `<voice>` says "now it". In a `<world>`, `from` and `to` take spoken words too.
- `motion` and `facts` print each second with its cause.

`<expect>` lines, in the scene they are about, say what must stay true. They draw nothing. `check` answers each with `kept` or `broken`, the numbers and what would fix it:

```html
<expect what="#jar" fills="35%" at="0s"/>                   its box covers at least 35% of the frame ("20% to 40%": a range)
<expect what="#lid" moves="up 200px" from="1s" to="1.8s"/>  at least that far. In a <world> also in units: "up 0.8"
<expect what="#coin" touches="#slot" at="#coin lands"/>     at that frame. Without a time: at some moment
<expect what="#jar" stays="in frame"/>                      whole, from its arrival to the end of the scene, or from= to=
<expect what="#bar" with="#count"/>                         they start and end together, within 0.1 s (within="0.2s")
<expect what="#lid lands" before="#steam" by="0.2s"/>       a thing (its start) or a moment
<expect what="#name" still="1s"/>                           there and at rest for the last second of the film
```

Times are seconds, `end` or a cause. `start` writes the first promises. Write the rest from the brief before you polish, and change one only when the film should change.

## Things that fall

Give a thing `lands` or `falls` and it falls, bounces, rolls, stacks and pushes the others by itself: flat (elements, letters, shapes and `<g>` in an `<svg>`) and in a `<world>` (`mesh`, `model`, `text`, `thing`, `group`). Read `motion` afterwards: it says when and where each thing lands, what meets what, and from when everything is still.

```html
<h1 split="letters" lands="0.9s" stagger="0.1s" sound="tick">SALE</h1>
<world><mesh shape="plane" size="30 1 30"/>
  <mesh id="box" shape="box" pos="0 0.5 0" lands="1.2s"/>
  <mesh id="lid" shape="box" size="1 0.3 1" pos="0 1.15 0" lands="1.8s"/>
  <mesh id="ball" shape="sphere" pos="-4 0.5 0" mass="6" falls="2.6s" push="#box 3.1s"/></world>
```

- `lands="1.8s"`: you place it where it comes to REST, it touches down at that second, and where it starts is worked out for you. This is the one to use for words, stacks and products. A second number is how far it falls: `lands="1.8s 6"` (units; px when flat). Without a time they land one after the other, the lowest first.
- `falls="0.5s"`: you place it where it STARTS and it is let go then. `falls` alone: it stands where it is until something hits it (pins, a tower), or falls at once if nothing holds it.
- `push="4 0 0"` is the speed it gets (units a second; flat: px, right and down, `push="900 -300"`). `push="#pins 1.5s"` aims it so it hits that thing at that second. It rolls if it stands on the ground, else it flies in an arc: the shorter the time, the flatter and harder the hit.
- `hang="0 3 0"`: it swings from that point (flat: `hang="540 0"`, in px).
- `soft` on what falls or lands: it squashes when it hits, by its speed, weight and softness, gets wider as it gets flatter, and springs back. `soft="0.2"` is a football, `0.5` (plain `soft`) a cushion, `1` jelly. When and where it touches stays the same, and `motion` says how far it squashes. Something that falls on a soft thing sinks into it, if the soft one has `falls` too. What lies on it, a cup on a cushion, goes down and up with it.
- `moves="door to=90 start=1 by=3"` on a thing gives it a ready movement: rope, chain, cloth, flag, curtain, door, wheel, pendulum, spring, arm, loose, stem, foot, thigh, shin, walker. A wrong name or value lists what there is. In a `<world>`:

```html
<mesh id="cord" shape="rope" path="0 4.9 0, 0 3 0" tube="0.03" moves="rope tied=#beam,#lamp"/>
<mesh id="cloth" shape="cloth" size="3 3" pos="0 2.4 0" turn="90 0 0" falls="0.5s"/>
<mesh id="flag" shape="cloth" size="2 1.2" pos="1 3 0" moves="flag wind=7 0 1"/>
<mesh id="door" shape="box" size="1.4 2.6 0.1" pos="-2 1.3 0" moves="door to=90 start=1 by=3"/>
```

  A rope starts along its `path`; `long` more than the path and it hangs through. `tied` is `start`, `end`, `both`, `off`, or the things its ends hang on. A cloth is `tied` at its `top`, `ends` (two upper corners), `corners` (all four), `left`, `right`, to a thing (`#rail`), or `off`: then it falls and drapes. In a flat film `moves` stands on any element, and a rope on a `<path>` or `<line>` of an `<svg>` (`long` in px); cloth needs a `<world>`. They pull and carry: a rope holds a lamp up, a tied cloth catches a ball. A door without `to` swings when something hits it.
- `moves="loose on=#head"`: an ear, a tail, an antenna. It is held at its foot (`at`), follows late and goes on swinging when the head stops: `swings` a second, `calm` seconds until it is still.
- A walk: move the body with a formula, the feet step under it by themselves and never slide while they are down. Draw the legs straight; the body goes down as far as the steps need. The other leg has `side=-1`. `weight=1` on a foot: the body goes over the foot it stands on. Arms: `upper-arm` and `forearm` find their body and swing against the leg on their side; `size=1` is like a person, 2 a cartoon. `jump=5.7 0.4` on a foot: the whole figure leaves the ground at 5.7 s, 0.4 high, and the knees bend before and after. The body may bend with `turn` about its hips, the feet stay. Ears and tails (`loose`) follow all of it. `motion` says when a limb covers the face for the camera, or goes into it: then use a smaller `size`, or turn the figure.

```html
<group id="hero" pos="{-4 + 6*ramp(t,0.5,5)} 0 0"><mesh id="body" shape="box" size="0.6 1 0.6" pos="0 1.55 0"/></group>
<mesh id="thighL" shape="capsule" size="0.2 0.56 0.2" pos="-4 0.84 -0.18" moves="thigh on=#hero"/>
<mesh id="shinL" shape="capsule" size="0.16 0.5 0.16" pos="-4 0.33 -0.18" moves="shin on=#thighL foot=#footL"/>
<mesh id="footL" shape="box" size="0.36 0.12 0.2" pos="-3.93 0.06 -0.18" moves="foot on=#hero side=1 weight=1 jump=6 0.4"/>
<mesh id="armL" shape="capsule" size="0.16 0.5 0.16" pos="-4 1.75 -0.4" moves="upper-arm size=1.3"/>
<mesh id="foreL" shape="capsule" size="0.14 0.46 0.14" pos="-4 1.3 -0.4" moves="forearm size=1.3"/>
```

- Your own movement is a few rules in the film, between `it` and the world (or `#other`). Places are shares of the thing: `0 -0.5 0` is the middle of its foot.

```html
<moves name="metronome" values="beat=1">hinge it at=0 -0.5 0 axis=0 0 1
motor turn to={30*sin(t*@beat*3.14)} force=20</moves>
<mesh shape="box" size="0.1 1.8 0.1" pos="0 0.9 0" moves="metronome beat=2"/>
```

  Rules: `keep` (a distance, `soft` makes it a spring), `pin` (a point), `hinge` (turns, `min` `max` in degrees), `slide` (along `axis`), `motor turn` or `motor move` (`to` or `speed`, `force` in times its own weight). `pin` and `hinge` with `swings=2 calm=1` spring back to how they stood. A rule also takes `damp`, `from`, `until` (seconds) and `break` (the load that tears it, in times its weight).
- `goal="turn 60 by 2s"`, `goal="move 3 by 2.5s"` (or `speed`): you say what must be true and when, the engine finds the push or the force of the motor. `motion` says what it found, or why it cannot be reached. `goal="stops at 3 0 1"` (x y z) and `goal="stands at 3 0 1 turns 2"` find the whole throw: it slides or rolls and stops there, or turns in the air and lands upright. `falls="1s"` says when it sets off. Else the direction of a push is yours: `push="0 0 -1"`.
- A ball rolls out by itself, by what it is made of: metal and glass far, rubber less, food and cloth soon. How far is an estimate for each material, not a measurement.
- `tips="1.5s"`: a standing thing falls over at that second, to the right; `tips="1.5s left"` (`front`, `back` in a world).
- Ready things know what they are made of: a basketball bounces, a book stays, a coin is heavy and rings. `made="wood"` says it for your own shapes, letters and models: wood, metal, stone, glass, ceramic, plastic, rubber, paper, cloth, food, leather, air. `surface="wood"` and `metal="1"` count too. `sound="auto"` on the thing or the film plays that material at every contact, louder for harder ones and lower for larger things.
- Letters and words of a 3D text fall one by one with `<text split="letters" lands="1s" stagger="0.2s">SALE</text>`.
- In a `<story>`: `drop #x` lets it fall in from above, `drop #x on #y` onto another, `let #x fall` lets go of what is there, `push #x to #y` throws it at something.
- `mass` (1 is usual, 10 knocks things over), `bounce` (0 to 0.95), `grip` (0 is ice). `gravity="0.17"` on the `<world>` or the `<scene>` is the moon. `sound="hit"` plays at each real contact, louder for harder ones.
- What stops things: in a `<world>` every thing that stands or moves there, the furniture of a `<set>` too (`solid="off"` lets them through). Flat: the bottom and side edges of the picture (`<scene solid="floor">` only the bottom, `solid="off"` none) and what you give `solid`. Give words `solid` and everything keeps off them.
- `<shot on="#box">` frames the place you wrote, so things fall into the picture. `move="follow"` follows the thing.
- Use a plain movement (`animation: drop`, `from="0 3 0"`) for one thing that comes in and stops, or when every curve must be exactly as you say. Use this when things touch each other, or must look like they have weight. Never both on one thing: put the plain movement on a parent or a child.

## 3D worlds

`postyframes schema 3d` lists every tag and attribute of this chapter in short.

A product shot that judges rate well: a light mood, a floor for the shadow, a printed label, the words in their own clear space above, a slow camera move.

```html
<world light="studio" fov="34" style="position: absolute; inset: 0px">
  <mesh shape="plane" size="30 1 30" color="#2a2420" shine="0.3"/>
  <mesh id="can" shape="cylinder" size="0.9 1.7 0.9" pos="0 0.85 0" color="#c9ccd1" metal="0.3" shine="0.85" turn="0 {t*12} 0">
    <skin width="1024" height="512">
      <div style="position:absolute; inset:0; background:linear-gradient(180deg,#123a5c,#0b2238)"></div>
      <div style="position:absolute; left:0; right:0; top:190px; text-align:center; font-size:76px; font-weight:800; color:#f4efe6">ORBIT</div>
      <div style="position:absolute; left:0; right:0; top:300px; text-align:center; font-size:28px; letter-spacing:8px; color:#8fd0ff">COLD BREW</div>
    </skin>
  </mesh>
  <shot on="can" angle="{20 - t*4}" height="low" clear="top 30%" push="1.06"/>
</world>
<h1 style="position:absolute; left:80px; right:80px; top:90px; margin:0; font-size:120px; line-height:1; color:#f4efe6; text-align:center">Steeped 18 hours</h1>
```

- A real 3D scene with depth, soft shadows, sun and sky light, drawn without a browser. It fills its box like a video; leave out `background` and what is behind it shows through.
- **Let `<shot>` place the camera.** You cannot see the frame while you write, so do not work out camera positions by hand: name what must be in the picture and what must stay free, and the engine finds the place where those objects fill the rest. It follows them while they move and stays above the floor.

  ```html
  <shot on="king" height="low" angle="{30 - t*3}" clear="top 30%"/>            the king, words above
  <shot at="2.4s" on="queen king" angle="10" clear="left 45%"/>                 glides over in 1.2 s to hold both, words on the left
  <shot at="6s" time="0" on="king" height="high" push="1.1"/>                   a cut, looking down, slowly closer
  <shot at="now it falls" time="0" on="king"/>       a cut on words of the `<voice>`; `<mood>`, `<morph>`, `<coat>` can too
  ```

  `on` lists the ids of meshes, models or groups (leave it out for everything but the floor). `angle` is where the camera stands in degrees around them (0 in front, 90 on the right), `height` is `low`, `eye`, `high`, `top` or degrees; both take formulas, for a slow turn. `clear` keeps a side free for words (`top 30%`, or two sides: `top 20% left 40%`). `clear="top"` without a number measures the words itself, `clear="words"` also finds their side. Where something large still comes into the words (an arm that swings up, a tower the camera passes, the glide to the next shot), the camera keeps back just as far as needed and comes closer again after it. `fill` (default 0.95) is how much of the free part they take, above 1 crops in for a close-up. `time` is the travel from the shot before, `push` the zoom by the end, `still` holds one place instead of following. With a `<shot>` the world's `camera`, `look` and `orbit` are not used.
- **Give every shot a `move`.** The camera is then on its way from the first frame, slows down softly by itself, and ends at the `angle` and `height` you give, with the objects of `on` whole in the picture.

  ```html
  <shot on="robot" move="follow" height="30" clear="top 28%"/>
  <shot at="3.5s" on="robot chair" move="orbit" by="40" angle="10" clear="top 28%"/>
  <shot at="6.8s" on="robot dock" move="lower" over="2.4s" height="10" clear="top 28%"/>
  ```

  `approach` comes closer, `orbit` goes round, `rise` starts low and climbs, `lower` starts high and comes down (a good close), `fly-over` goes up over the thing and down again, `follow` stays close to one that travels, `reveal` starts on the first id and opens to all of them (with one id: from a close-up to the whole), `handover` goes from one id to the next: `on="telescope planet"`. `by` is how many degrees it turns, climbs or comes down (minus goes the other way), `over="2.4s"` ends the move early and leaves a slow drift, for a calm close. `drift="4"` is how many degrees a second the camera goes on turning after its move (3 when you say nothing). For a camera that stands still after its move write `drift="0"` on the `<shot>`, or on the `<world>` for all of them; a `<shot>` without a `move`, or with `still`, stands by itself.
- **`alive="yes"` on `<film>`** keeps quiet stretches moving, and `start` writes it: every 3D camera drifts 4° a second unless its `<world>` or `<shot>` says another `drift`, and a large flat drawing comes slowly closer as far as it fits, never over the words. Take it out and everything stands still between its movements.
- **Ready places: start here, a bare floor loses.** `<set name="meadow"/>` inside a `<world>` builds the whole place in one line: ground, background layers and small things, with the middle free for your product and a calm upper part for words.

  ```html
  <world light="day" fov="34" style="position: absolute; inset: 0px">
    <set name="meadow" colors="#6fa14a #ffffff #f3c53c #7a5fd0"/>
    <thing name="tent" id="tent"/>
    <shot on="tent" move="approach" angle="12" height="8" fill="0.75" clear="top 30%"/>
  </world>
  ```

  There are `meadow`, `forest`, `living-room`, `kitchen`, `stage`, `cafe-table`, `desk`, `street`, `beach`, `lake`, `terrace` and `workshop`. `postyframes sets` tells what each shows, `postyframes sets kitchen` its colours, joints, free space and camera. The product stands on y 0 everywhere, also on a table or counter. Leave out your own floor and `background`. `without="toolbox"` takes a thing out of the place when your own stands in front of it (`start` does this for the main object). `seed="3"` scatters the plants and stones differently, `wind="0"` stops the leaves. Lamps and windows switch on by themselves in a `night`, `golden` or `studio` light and follow each `<mood light>`; `light="{ramp(t, 1, 2)}"` takes them over. Outdoor places look best in `day`, `golden` and `night`: `studio` leaves their background black. Use `fill="0.7"` to `0.8` so that the place is seen, and keep the camera's angle between -35 and 35.
- **Ready 3D objects: look here before you build one from shapes.** `postyframes things 3d` lists 156 finished objects (furniture, vehicles, plants, devices, food and drink, kitchen, beauty, health, cleaning, sport, music, pets, toys, money, chess pieces, buildings, tools, camping). Inside a `<world>`: `<thing name="scooter" id="scooter" pos="1 0 0" turn="0 20 0" scale="1" colors="#2f6fed #1b1c20" wheel="{-90*t}" light="{ramp(t, 1, 1.5)}"/>`. They stand on y 0 at sizes that fit each other. `postyframes things 3d scooter` tells the size, what each colour is and the joints: attributes that move a part and take formulas (a lamp's `arm`, a box's `open`, a plant's `grow`). Animate the joints, not only the camera.
- **An app on a phone or laptop.** `<thing name="phone" screen="app.mp4"/>` (or a picture) fills exactly the screen, cut from the middle; `screen-fit="contain"` keeps all of it. For the video on it: `screen-start`, `screen-skip`, `screen-loop`, `screen-volume` (silent without it); plain `loop` and `volume` mean the thing itself. Better than a video is your own HTML: `<thing name="phone" id="phone"><skin>…</skin></thing>`, 390 px wide on the phone, 1280 on the laptop, where a `<story>` can tap, type and mark. `postyframes things 3d phone` prints one to copy. Keep words there above 30 px and the screen within 35 degrees of the camera; `facts` tells both.
- **Details of middle size make a thing look real.** A plain box or cylinder that fills more than about a twentieth of the picture looks like a toy. Give it two or three different details, each between a seventh and a third as wide as the thing itself: a printed label, a tape, a cap, a knob, a door. Put something smaller into each, because a blank label adds little: words on the label, ribs on the cap, a handle on the door. Copies must not all be alike: give them slightly different tones, and only one of them a detail that the others do not have, like a strip of tape (`strip="1"` on a ready `cardboard-box`). Small changes of size and turn hardly show. `postyframes guide 3d 2` has five recipes to copy: a parcel, a printed bottle, a book, a wooden box, the front of a machine.
- **Five recipes for details.** Copy one, then change its words, colours and sizes. Each stands on y 0 and faces the camera.

  A parcel:

  ```html
  <group id="parcel">
    <mesh shape="box" size="1.2 0.94 1" pos="0 0.47 0" round="0.02" color="#c9965e"/>
    <mesh shape="box" size="0.2 0.02 1.01" pos="0 0.94 0" color="#e0c49a" shine="0.5"/>
    <mesh shape="box" size="0.2 0.24 0.01" pos="0 0.83 0.5" color="#e0c49a" shine="0.5"/>
    <mesh shape="cut" d="M50 0 L100 50 H70 V100 H30 V50 H0 Z" size="0.17 0.24 0.01" pos="-0.42 0.1 0.5" color="#6b4527"/>
    <mesh shape="box" size="0.42 0.28 0.01" pos="0.32 0.27 0.5"><skin width="420" height="280"><div style="position:absolute; inset:0; background:#f6f2e8"></div><div style="position:absolute; left:28px; top:22px; font-size:52px; font-weight:800; color:#2b2b2b">LISBON</div><div style="position:absolute; left:28px; top:104px; width:240px; height:14px; background:#777"></div><div style="position:absolute; left:28px; top:134px; width:170px; height:14px; background:#777"></div><div style="position:absolute; left:28px; right:28px; bottom:24px; height:76px; background:repeating-linear-gradient(90deg,#222 0px 6px,#f6f2e8 6px 14px,#222 14px 26px,#f6f2e8 26px 34px)"></div></skin></mesh>
  </group>
  ```

  Five parcels that are not all alike: two tones, a small turn, and a strip of tape on the fourth only (`i` counts from 0). `random(i)` is the same on every render. The other details of the parcel go into the same `<group>`. A ready thing takes it too: `strip="{i == 3 ? 1 : 0}"`.

  ```html
  <repeat n="5" as="i"><group id="parcel{i}" pos="{-2.8 + i*1.4} 0 0" turn="0 {10*random(i) - 5} 0">
    <mesh shape="box" size="1.2 0.94 1" pos="0 0.47 0" round="0.02" color="#d6a56d #b5824c {random(i + 80)}"/>
    <mesh shape="box" size="1.19 0.07 0.012" pos="0 0.56 0.5" turn="0 0 7" color="#e0c49a" shine="0.5" opacity="{i == 3 ? 1 : 0}"/>
  </group></repeat>
  ```

  A printed bottle (for a can: the same label on a `cylinder`, a thin `torus` at each end):

  ```html
  <group id="bottle">
    <mesh shape="lathe" profile="0 0, 0.3 0, 0.34 0.04, 0.34 0.95, 0.13 1.25, 0.13 1.5" color="#2f5d4a" shine="0.8"/>
    <mesh shape="cylinder" size="0.72 0.56 0.72" pos="0 0.5 0"><skin width="1200" height="320"><div style="position:absolute; inset:0; background:#f3ead6"></div><div style="position:absolute; left:0; right:0; top:0; height:34px; background:#d9822b"></div><div style="position:absolute; left:0; right:0; bottom:0; height:16px; background:#d9822b"></div><div style="position:absolute; left:0; right:0; top:84px; text-align:center; font-size:92px; font-weight:800; color:#23352d">OLIVA</div><div style="position:absolute; left:0; right:0; top:212px; text-align:center; font-size:34px; letter-spacing:6px; color:#d9822b">COLD PRESSED</div></skin></mesh>
    <mesh shape="cylinder" size="0.31 0.2 0.31" pos="0 1.45 0" color="#d9822b" shine="0.5"/>
    <mesh shape="cylinder" size="0.33 0.05 0.33" pos="0 1.31 0" color="#b5651a" shine="0.5"/>
    <repeat n="24" as="k"><mesh shape="box" size="0.014 0.17 0.014" pos="{0.156*sin(k*15*3.1416/180)} 1.45 {0.156*cos(k*15*3.1416/180)}" color="#b5651a"/></repeat>
  </group>
  ```

  A book, standing:

  ```html
  <group id="book">
    <mesh shape="box" size="0.8 1.1 0.03" pos="0 0.55 0.1"><skin width="800" height="1100"><div style="position:absolute; inset:0; background:#27466b"></div><div style="position:absolute; left:0; top:0; bottom:0; width:70px; background:#1b3352"></div><div style="position:absolute; left:130px; top:110px; right:60px; font-size:120px; line-height:1.05; font-weight:800; color:#f2e3c0">The Long Tide</div><div style="position:absolute; left:130px; top:560px; width:260px; height:260px; border-radius:130px; background:#e0a13c"></div><div style="position:absolute; left:130px; bottom:90px; font-size:56px; color:#f2e3c0">M. Hale</div></skin></mesh>
    <mesh shape="box" size="0.8 1.1 0.03" pos="0 0.55 -0.1" round="0.01" color="#27466b"/>
    <mesh shape="box" size="0.04 1.1 0.2" pos="-0.4 0.55 0" round="0.015" color="#1b3352"/>
    <mesh shape="box" size="0.75 1.04 0.17" pos="0 0.55 0"><skin width="64" height="512"><div style="position:absolute; inset:0; background:repeating-linear-gradient(90deg,#efe6d2 0px 5px,#cfc3a8 5px 7px)"></div></skin></mesh>
  </group>
  ```

  A wooden box: planks with gaps before a dark inside:

  ```html
  <group id="crate">
    <mesh shape="box" size="1.14 0.88 0.84" pos="0 0.45 0" color="#4a3018"/>
    <repeat n="2" as="k"><mesh shape="box" size="1.2 0.2 0.9" pos="0 {0.11 + k*0.454} 0" round="0.012" color="#c0915b" surface="wood"/>
    <mesh shape="box" size="1.2 0.2 0.9" pos="0 {0.337 + k*0.454} 0" round="0.012" color="#a3743f" surface="wood"/></repeat>
    <repeat n="2" as="k"><mesh shape="box" size="0.14 0.9 0.04" pos="{-0.5 + k} 0.45 0.46" round="0.01" color="#a87843" surface="wood"/>
    <repeat n="4" as="m"><mesh shape="sphere" size="0.035 0.035 0.02" pos="{-0.5 + k} {0.11 + m*0.227} 0.482" color="#5b5b5b" metal="1"/></repeat></repeat>
    <text size="0.17" depth="0.006" pos="0 0.27 0.448" color="#4a3018">FRAGILE</text>
  </group>
  ```

  The front of a machine or device:

  ```html
  <group id="machine">
    <mesh shape="box" size="1.1 1.3 0.8" pos="0 0.7 0" round="0.05" color="#dfe3e6" shine="0.5"/>
    <mesh shape="box" size="0.94 0.62 0.02" pos="0 0.42 0.4" round="0.01" color="#c3c9ce" shine="0.5"/>
    <mesh shape="box" size="0.3 0.035 0.05" pos="0 0.64 0.43" round="0.015" color="#8d959c" metal="1"/>
    <mesh shape="box" size="0.46 0.26 0.02" pos="-0.22 1.08 0.4"><skin width="460" height="260"><div style="position:absolute; inset:0; background:#10242c"></div><div style="position:absolute; left:30px; top:20px; font-size:120px; font-weight:700; color:#7fe3c4">42°</div><div style="position:absolute; left:34px; bottom:34px; width:280px; height:18px; background:#2f8f7a"></div></skin></mesh>
    <mesh shape="cylinder" size="0.22 0.05 0.22" pos="0.35 1.08 0.42" turn="90 0 0" color="#5c656d" shine="0.6"/>
    <mesh shape="box" size="0.02 0.09 0.01" pos="0.35 1.13 0.45" color="#ffffff"/>
    <repeat n="6" as="k"><mesh shape="box" size="0.6 0.022 0.01" pos="0 {0.2 + k*0.05} 0.41" color="#6d757c"/></repeat>
    <repeat n="2" as="k"><mesh shape="cylinder" size="0.12 0.06 0.12" pos="{-0.42 + k*0.84} 0.03 0.28" color="#2d3237"/></repeat>
  </group>
  ```
- **Five looks for a product scene.** Copy one when the brief names no place, put your things on it and change the colours. In each the top of the table is y 0.

  Clean studio, bright and calm:

  ```html
  <world light="soft" sun="-0.9 1.5 1.1" background="#e3e8ee" sky="#e8ecf2" ground="#c4ccd6" fov="30" style="position: absolute; inset: 0px">
    <mesh shape="sweep" size="30 12 12" pos="0 -0.16 0" color="#d5dce5"/>
    <mesh shape="box" size="4.6 0.16 2.4" pos="0 -0.08 0" round="0.06" color="#c3ccd8"/>
    <thing name="cup" id="cup" colors="#ff5a36 #3a1c12 #ff5a36"/>
    <shot on="cup" move="orbit" by="30" angle="12" height="18" clear="top 26%"/>
  </world>
  ```

  A white table on a white background vanishes: keep the table one step darker, one thing in a strong colour and the others pale.

  Film close-up, dark and warm:

  ```html
  <world light="studio" background="#120e0c" ground="#1b1411" sky="#2a2220" focus="2" fov="30" style="position: absolute; inset: 0px">
    <mesh shape="box" size="6.4 0.16 2.6" pos="0 -0.08 0" round="0.03" color="#2b1c14" surface="wood" shine="0.6"/>
    <light pos="-3.2 2.6 1.6" to="0.3 0.3 0" cone="60" beam="0" power="6" reach="9" color="#ffc987"/>
    <light pos="3 1.6 -2.4" color="#7f9cff" power="0.7" reach="6"/>
    <thing name="cup" id="cup" colors="#c98f4a #1c0f08 #b07a3c"/>
    <shot on="cup" move="approach" angle="20" height="16" clear="top 26%"/>
  </world>
  ```

  Keep `beam="0"` on the warm lamp: a beam you can see lays a brown fog over everything.

  Evening lamp, cosy:

  ```html
  <world light="night" background="#20283a" sky="#3a4356" ground="#1f222b" fov="30" style="position: absolute; inset: 0px">
    <mesh shape="box" size="6.4 0.16 2.6" pos="0 -0.08 0" round="0.03" color="#6b4429" surface="wood"/>
    <mesh shape="box" size="30 14 0.2" pos="0 2 -2.2" color="#4d5668"/>
    <thing name="cup" id="cup" pos="-0.6 0 0"/>
    <thing name="desk-lamp" id="lamp" pos="1.4 0 -0.7" turn="0 200 0" colors="#d9a04a #ffe0a0 #2a2f3a" power="1.4"/>
    <light pos="0.4 1.5 0.5" color="#ffb560" power="2.2" reach="5"/>
    <shot on="cup lamp" move="approach" angle="-8" height="14" clear="top 26%"/>
  </world>
  ```

  Put the lamp on the free side, never behind a large thing, and name it in `on`: a lamp nobody sees makes the picture only dark.

  Bright day, outdoors:

  ```html
  <world light="day" sun="1.2 1.6 1.4" background="sky #4aa3e8 #cfeaf8" fov="30" style="position: absolute; inset: 0px">
    <mesh shape="plane" size="90 1 90" pos="0 -1.4 0" color="#9cc596"/>
    <mesh shape="box" size="6.4 0.16 2.6" pos="0 -0.08 0" round="0.05" color="#f0dcae" shine="0.4"/>
    <thing name="cup" id="cup" colors="#ffffff #4a2c1a #ef6a4a"/>
    <shot on="cup" move="orbit" by="-24" angle="14" height="10" clear="top 26%"/>
  </world>
  ```

  Pure colours everywhere make a toy: table and ground calm, only the small things strong.

  Morning window, warm and quiet:

  ```html
  <world light="day" window="5x4" window-size="4 2.7" window-soft="0.7" sun="-1.5 1.15 0.9" sunlight="#ffe4b8" sky="#bcb4aa" ground="#9a8264" background="#efe2cb" focus="soft" fov="30" style="position: absolute; inset: 0px">
    <mesh shape="box" size="6.4 0.16 2.6" pos="0.2 -0.08 -0.1" round="0.03" color="#b98a58" surface="wood" grain="0.8"/>
    <mesh shape="box" size="14 7 0.2" pos="0 2 -2.2" color="#f6efe2"/>
    <thing name="cardboard-box" id="parcel" open="0" tape="1" pos="-0.95 0 -0.2" turn="0 14 0"/>
    <thing name="book" id="book" open="0" pos="0.1 0 0.15" turn="0 -10 0" colors="#5c7a4f #f6efdc #f0d9a0"/>
    <thing name="cup" id="cup" pos="1.45 0 -0.1" turn="0 -25 0" scale="0.8" colors="#f6efe2 #4a2c1a #d98a4e"/>
    <shot on="cup parcel book" move="reveal" angle="-12" height="16" clear="top 24%"/>
  </world>
  ```

  The light lies on the right of the wall: put the words at the top left on the plain part, in cream.
- **Not built in? Fetch it.** About 6,800 more objects can be fetched, one at a time: real ones by NVIDIA (food, tools, furniture, forklifts, at their real size in metres) and low-poly ones by Kenney (vehicles, buildings, plants, toy figures). `postyframes things 3d forklift` shows both kinds with size, colours and the exact line; `postyframes fetch object forklift-blue-a01` brings it, once. Then `<thing name="forklift-blue-a01" id="lift" scale="2.2"/>` works like a built-in one, without network, but has no `colors` and no joints. `scale` is its longest side. Animated ones take `play="Run"`. In a film where things fall, the weight comes with it. Real and low-poly ones in one film look like two films: use one kind. `check` and `render` print the credit it owes, and `render` writes it beside the video as `.credits.txt`: it belongs in the description. To move a film to another computer: `postyframes fetch object forklift-blue-a01 -o assets`.
- Shapes for your own objects: `pipe` with `path="0 0 0, 0 1 0, 0.5 1.4 0"` and `tube="0.05"` (a smooth bent tube: frames, handles, cables, stems), `leaf` with `size="0.5 1 1.4"` and `bend="0.35"`, and `cut` with `d="M0 0 …"` (an SVG outline) and `size="1 0.8 0.2"` (a flat shape with thickness). For places of your own: `grass`, `flowers`, `ferns`, `stones` (scattered over `size`, `n` of them in the colours of `tones`, `clear="1.5"` leaves the middle free), `leaves` (a tree crown or hedge), `fir`, `hills` with `woods` of the same size and seed on them, `curtain`, and `sweep` (a studio backdrop that curves up from the floor). `sway="0.05"` moves plants in the wind.
- **Something that travels gets a `path`, not a formula.** `<thing name="van" id="van" path="-9 0 1, -1 0 1, 1 0 -1, 1 0 -8" time="7s" turn/>`, also on a `<group>`, `<mesh>`, `<model>` or `<text>`.
  - A point is `x y z`, `#id` (the place of a thing; for a drawn `pipe` its whole line) or `here` (its own `pos`). The way through them is a smooth curve. It starts and stops softly, slows in corners by itself and takes exactly `time`, from `at`.
  - A second after a point says when it is there: `4 0 0 3s`. The same point twice is a wait: `4 0 0 3s, 4 0 0 4.5s`. `loop` starts again; when the last point is the first one it goes round without stopping. `ease="linear"` keeps one speed.
  - A bare `turn` makes it look where it goes. Library things know their front (`postyframes things 3d van` tells it) and their wheels roll by themselves. In your own mesh or group the front is +x. `travelled` is how far it has gone, for wheels of your own with radius 0.4: `turn="0 0 {-travelled*57.3/0.4}"`.
  - `postyframes motion` tells the length, the fastest moment, the tightest corner and the waits. A `pipe`, `rope` or `chain` keeps `path` as its shape: put it in a `<group>` to move it.
  - `turn lean` leans into the curves as far as its speed asks for: bikes, skaters, planes. `lean="0.5"` is half of it, `lean="-0.1"` the small outward lean of a car.
  - `ground` follows hills, ramps, kerbs and stairs: y in the points is then the height over the ground. With `turn` it tilts on the slope, and it flies where the ground drops away. A walking figure whose body has it steps on the stairs.
  - `check` names a wall it goes through, with the point to move, and a curve that is too sharp for its speed.
  - The camera can fly too: `<shot path="0 2 9, 4 2 5, 6 1.5 0" on="van"/>` follows the points until the next shot and looks at the van.
- **Give every object the brief names an `id`** (`<group id="lamp">`). `postyframes motion` then tells, without a picture, where each one is, when an edge cuts it, when it is out of the picture and which words it is behind, how large the main object is and when the camera stands still; `check` warns `small-3d`, `still-camera`, `still-start`, `cut-start`, `cut-close`, `cut-3d` and `words-over-3d` with the object's name and the seconds. `postyframes facts` lists what is nearer the camera than what the `<shot on>` looks at: its share of the picture, how much of the main object it hides, and from when to when. A table top the object stands on is listed too, so look at the picture before you move anything. It also lists each thing with an `id` that stands still and touches nothing, and two that are inside each other, with the change of `pos` that cures it. What flies, hangs in the sky or lies in a box may be meant.
- `<let open="ramp(t, 1, 2)"/>` inside `<world>` names a value for every formula in it: `turn="0 0 {-80*open}"`. A moment can be named too: `<let touch="#ball meets #cup" tip="ramp(t, touch, touch + 0.5)"/>` with `turn="0 0 {-90*tip}"` on the cup. The two are measured on their real shapes in the world.
- Give things a real surface: `surface="wood"`, `planks` (floorboards; a wooden floor gets them by itself), `stone`, `marble`, `brushed` (metal), `crust` (bread, pastry), `brick`, `grass`, `fabric` or `rock`, tinted by `color`, with fine relief that catches the light. `grain="2"` makes the pattern twice as large. Plain colour on every object looks like a toy: a table is wood, a plinth is marble or stone, a floor outdoors is grass, a watch case is `metal="1" surface="brushed"`.
- `<mesh shape>`: `box`, `sphere`, `cylinder`, `capsule` (rounded ends: loaves, pills, bars), `cone`, `torus`, `wedge` (a roof), `pyramid`, `plane`. `round="0.08"` rounds the edges of a box, a `cut` and 3D `<text>` (they look made, not toy-like; letters: 0.02); `tube="0.08"` makes a torus a thin ring instead of a donut (`size` is the ring's outside width and `tube` the tube's radius as a share of half of it, from 0.01 to 0.5: `size="2" tube="0.1"` is a tube 0.2 thick, so for a tube `k` units thick write `tube` = k / size; a `size` formula thickens the tube with the ring); `arc="180"` keeps only half of it (with `turn="90 0 0"` it stands up as an arch: a padlock's shackle, a cup's handle). `size` is wide, high, deep (one number for all three). `pos` is the middle of all of these, so a box 1 high stands on the floor with `pos="0 0.5 0"`; a `plane` lies at its `pos`. `<thing>`, `<model>`, `<text>`, `<flame>` and the shapes `lathe`, `cut`, `pressed` and `mountain` stand on their `pos`; `curtain` hangs down from it, and a `flag` has it at the middle of its left edge. `<model src>` loads a local `.glb` or `.gltf` with its colours and texture, made 1 unit large and standing on y 0; `fit="none"` keeps the size and origin of the file, for parts that belong together. Use `.glb` in the web library.
- `<text size="1" depth="0.2" color="#d4a64a" edge="#7a5a20" metal="1">Halo</text>`: solid 3D letters in the film's font (`font="Inter"`, `weight="700"` to change), standing on y 0 and centred on x 0, facing the camera. `size` is the letter size in units, `edge` colours the sides. `fit="6"` makes the words smaller when they would be wider than 6 units.
- A model keeps its own materials, textures, bones and animations. It plays its first animation on a loop; `play="Walk"` picks one by name (check says which names it has), `play="none"` holds it still, `speed="1.5"` plays it faster.
- On each: `pos="x y z"`, `turn="x y z"` in degrees, `scale`, `color`, `shine` (0 matte to 1 glossy), `metal="1"` (reflects the sky and ground, for chrome and gold), `opacity="0.3"` (see-through: thin panes, bubbles; models keep their own see-through and cut-out parts), `glass` (solid glass, see below), `texture="label.png"` (a picture wrapped round it: round a cylinder like a can's label, with the picture's middle facing you; on each side of a box), `flat` (sharp faces), `from="1s"` and `to="3s"` to show it only then. Round shapes choose how many sides they need by themselves; `detail="24"` overrules that. A formula with t can move these: `turn="0 {t*90} 0"`, `pos`, `scale`, `opacity` and `sway` on every object; `size` of a `<mesh>`, `bend` of a leaf, `wave` of a flag; `power`, `reach`, `to`, `cone` and `beam` of a `<light>`; `power` of a `<flame>`; `speed` of a `<model>`; `angle` and `height` of a `<shot>`; `camera`, `look`, `fov`, `sun`, `haze`, `spot` and `stars` of the `<world>`; and the joints of ready objects. Everything else (`shine`, `metal`, `detail`, `seed`, `round`, `tube`, times) takes a plain value: `shine="{t}"` is an error in `check`, and so is an attribute the tag does not have. A colour can change too: `color="#ffffff #3b6cff {ramp(t, 1, 1.5)}"` goes from the first colour to the second as the formula goes from 0 to 1 (`{t > 1 ? 1 : 0}` switches at once). In a `<repeat>` this gives each copy its own tone, in every place that takes a colour.
- `glass` makes a mesh real glass: what stands behind it is seen bent through it, a ball turns it upside down. `color` is the tint, stronger where the glass is thicker. For a bottle or tumbler draw the wall with its inside, `profile="0 0, 0.36 0, 0.42 1.1, 0.39 1.1, 0.36 0.05, 0 0.05"`, and put `glass="water"` in it, a hair wider than the inside: `profile="0 0.04, 0.362 0.04, 0.382 0.75, 0 0.75"`. It needs something behind it to bend: stripes, a label, words. Words you must read go beside it, not behind.
- Shapes with character: `shape="lathe" profile="0 0, 0.4 0, 0.45 0.7, 0.16 1, 0.16 1.3"` turns an outline (radius then height, from the bottom up) into a bottle, jar, vase, cup, lamp or chess piece; bends are smoothed, sharp corners stay. `shape="mountain" size="9 4 9" seed="3" snow="0.6"` is a natural peak standing on its `pos` (snow above 60% of its height; its top is at about 0.97 of the height). `shape="pressed" size="2.4 0.1 1.6" deep="0.05" ink="#1B2240" d="M0 0 H150 V100 H0 Z M75 80 L60 30 H90 Z"` is a lying plate with shapes really pressed into it (first the plate's outline, then each shape; `ink` colours their floor): letterpress, a tray, a mould. `shape="flag" size="1.1 0.6"` waves from its left edge (`wave` how far, `wind` how fast).
- **A body that is no box and no turned shape** (a shoe, a car, an animal, a boat, a bottle that is wider than deep): `<mesh shape="body" cuts="0 0.2 0.2, 0.3 0.9 0.6, 1.8 1 0.8 0.1, 2.6 0.7 0.3" round="0.8" color="#c33"/>`. Each cut is where it lies along x, how wide (z), how high (y) and, if you like, how far its middle is lifted. Give 2 to 64 cuts, most bodies need 4 to 12: the engine joins them smoothly, never thicker than the cuts themselves, and closes both ends: flat, or to a point where a cut is `0 0`. `round` goes from 0 (a box with four corners) to 1 (an ellipse, also without `round`). Its `pos` is where 0 with lift 0, so for a flat underside lift every cut by half its height; `turn="0 0 90"` stands it up. A nose that is round and not pointed takes two or three small cuts close together. `texture` runs along it, its middle in front. Every cut is one closed outline, the same left and right: legs, wheels, ears and a sole are bodies of their own in one `<group>`.
- `<flame pos="0 1.1 0" size="0.4"/>` is a living flame that flickers and lights what is around it (`power` for how much, `light="off"` for none); light it with `from="2s"` or `scale="{min(1, t)}"`. Use it for candles, lanterns, ovens and fires instead of building one from shapes.
- A large `plane` floor (12 units or more) melts into the background on its own, so there is no horizon line behind a product. With a `sky` background the sun shows where `sun` points: `sun="0.9 0.5 -2"` puts it in view behind the scene.
- `<group pos turn scale opacity from to>` holds parts that move as one: build a padlock, a watch or a truck once, then move the group. Groups go inside groups, and everything in one turns around the group's `pos`, so a lid or a shackle swings on its hinge: `<group pos="0.4 1 0" turn="0 {-60*max(0, 1 - t)} 0"><mesh shape="torus" arc="180" size="0.9" tube="0.09" metal="1" turn="90 0 0" pos="-0.4 0.1 0"/></group>`.
- `size` and `opacity` take formulas too: a bar grows from the floor with `size="0.3 {h} 0.3" pos="0 {h/2} 0"` (write the same formula for h in both), a thing fades with `opacity="{1 - t}"`.
- `<light pos="0 1.4 0" color="#ff9d45" power="2" reach="6"/>` is a lamp inside the scene: a candle, a lit window, headlights, a glowing screen. `reach` is where its light ends, in units; `power` can flicker or switch on: `power="{(2 + 0.3*sin(t*17))*min(1, t)}"`. Without `to` it throws no shadow. It shows no bulb: add a `glow` mesh or particles at the same place. It shows best with `light="night"` or `light="studio"`.
- A spotlight, desk lamp, headlight, torch or stage light is a `<light>` with `to`: `<light pos="0 2 0" to="0 0 0" cone="50" beam="0.35" color="#ffd08a" power="3"/>`. `cone` is how wide it opens in degrees, `beam` how much of the light is seen in the air (0 for none). It throws real shadows. Put it inside the lamp head's `<group>` with `to` straight below it, and the light follows the head when it bends or drives. Never build a beam from a see-through cone: it looks like an object.
- **Water.** `<mesh id="sea" shape="sea" size="60 0.7 26" length="4.5" pos="0 0.05 -10" color="#1f8fa6" shore/>` is a sea with waves that roll to the front, foam on the crests and light on the water. `size` is width, wave height, depth; `length` is the distance between waves; `wind` their speed. With `shore` its front edge washes up and down a beach: lay a sand-coloured `plane` with `surface="stone"` just under it. A sea 10 units or more wide and deep runs on to the horizon. `surface="water"` on a `plane`, a flat `cylinder` or a `cut` is still water: a pool, a lake, a puddle with an outline of its own. Water mirrors what stands on it by itself: never draw the reflection.
- **Wet ground.** `wet="0.8"` on a `plane`, or on `<world>` for all its floors, is ground after rain: darker, with puddles, and it mirrors what stands on it. A floor with `shine` above 0.55 mirrors softly too, like a polished table.
- **Depth.** `focus="soft"` on `<world>` blurs what lies far behind the objects in the `on` of the shot, like a real lens; the objects themselves and what stands before them stay sharp. `focus="2"` is stronger (up to 4), `focus="off"` keeps everything sharp. `start` writes it.
- **`float`** on a `<group>` makes it ride the waves: it rises, falls and tilts with the water at its place, `<group id="board" float pos="{-3 + t} 0.04 -5">`. Move it with `pos` as usual; y is how high it sits above the water.
- `<skin width="1024" height="512">…HTML…</skin>` inside a `<mesh>` paints that HTML (words, gradients, SVG, pictures) onto the object: a can label, a box's print, a poster on a wall. On a cylinder or sphere it wraps all the way round, its middle facing the camera at the start; on a box each face shows it. A painted can reads best with `metal="0.3" shine="0.8"`; full metal darkens the paint. What moves in that HTML (`animation`, formulas) moves on the object.
- **Steam and smoke.** `<steam on="#cup"/>` rises from the thing itself: from its opening when it is hollow, from the spout or chimney of a kettle or house, else from its top, and it moves along with it. `facts` says from where. `at="0.4 2.1 0"` is a point on that thing (a chimney). `from="1s"` lets it grow from its foot, `to="4s"` lets the rest rise away; without them it is there from the first picture. `strength` 0 to 1, `size` how high (1), `wind` -1 to 1, `kind="smoke"` is thin smoke from a chimney, a candle or a pan, not a fire and not a thick cloud. On a drawing outside a `<world>` it is the same word, with `at="50% 10%"`. Glass does not bend it, polished floors do not mirror it, and it wants a camera less than 50 degrees above it.
- `<particles>` for bubbles, flame and sparks: `pos` (where they start), `rate` (a second), `life` (seconds each lives), `speed="0 1 0"` (where they fly), `spread`, `size`, `grow` (size at the end, 3 = three times), `gravity`, `color`, `opacity`, `from`/`to`. They fade in and out on their own. `rate`, `speed`, `spread` and `size` take formulas, and each particle keeps what it was born with: `rate="{140*ramp(t, 5, 7.5)}"` is an eruption that builds up. Bubbles: `shine="1" opacity="0.8"`; a cloud of dust: `opacity="0.35" grow="4"` (with `grow` above 1.2 and no gravity they join into one soft body); flame and sparks: `glow` (they give light, no shading). Fizz: `<particles pos="0 0.1 0" rate="25" life="1.6" speed="0 0.95 0" spread="0.12" size="0.05" color="#ffffff" opacity="0.8" shine="1"/>`. A rocket: `<particles pos="0 -0.6 0" rate="160" life="0.35" speed="0 -2.4 0" spread="0.18" size="0.12" grow="0.2" color="#ffb347" glow/>` plus a smoke one under it.
- `glow` on any mesh makes it give light (lamps, screens, a lit door, neon). A glow with `opacity` up to 0.95 only adds light and hides nothing behind it; to cover something, use `opacity="1"` or leave out `glow`.
- `postyframes start brief.md --film N -o filmN.html` writes a draft of the whole film when the brief says 3D: the place, the objects the brief names, each movement at its time, changing light, the words in clear space, and a camera with a move in every shot. Each beat is a named value (`<let come_in="ramp(t, -0.5, 1.4)" …/>`): change its two times to move it. A beat that another causes is written that way (`cup_ends="#cup ends"`), so it follows. Then make it yours: more of the brief's world, better surfaces, finer movements.
- **A thing the library does not have.** `start` never puts another object in its place without telling you. When a closer one can be fetched, its opening lines give the command and the size; one already on this computer is used at once. `start` itself downloads nothing. A true relative stands in with a note (a car for a taxi); anything else is plain blocks in the right proportions: `<group data-stand-in="tractor">`. The output line begins with `STAND-IN`, and a `<note>` in the film says what is missing, which library objects are closest and how to build it from `<mesh>` and `<group>`. `check` warns (`stand-in`) until you build it: set the big blocks first, add the two or three parts a stranger names it by, then delete `data-stand-in` and the note.
- Start every world from a light mood: `light="day"` (sun, blue sky, haze), `golden` (low warm sun), `studio` (dark stage, pool of light, for products and metal), `soft` (bright, shadowless-looking, for clean product shots) or `night`. Anything you also give (`sun`, `sunlight` (the sun's colour), `sky`, `ground`, `background`, `haze`) wins. Colour the things themselves: a grey world looks unfinished.
- **Light that changes during a scene** (day to evening, a lamp-lit night, a studio that opens into a landscape): `<mood at="3s" over="4s" light="golden"/>` inside the `<world>`. Sun, shadows, sky, ground and haze move there together; several `<mood>` follow each other. Give single values to change only those: `<mood at="2s" over="1s" sun="0.8 0.3 -2"/>`. Never cross-fade two copies of a scene for this.
- `background="sky #4a82cf"` draws a real sky (that colour overhead, paler at the horizon); a second colour is the horizon: `background="sky #5f7fc4 #ffc08a"` is a sunset. `stars="1"` puts stars in it (`night` has them; 3 = full of stars). On a plain colour they are all around, also below: `background="#05060c" stars="4"` is space; `haze="40"` fades far things into it, for depth.
- **Space.** Combine these: `<world light="space">` is black all around with stars and no horizon, and shadows are really dark; `stars="1"` to `6` and `sun="x y z"` (where the light comes from) win over it. `air="0.05"` on a sphere makes it a glow round the ball inside it, not a ball: `<mesh shape="sphere" size="2" texture="earth.jpg"/><mesh shape="sphere" size="2.1" color="#5b9dff" air="0.05"/>`. It is `air` times larger than the ball (2 × 1.05), brightest at the edge, and only on the side of the sun. With `glow` it shines all around, the corona of a sun: `<mesh shape="sphere" size="3" color="#ffe2a8" glow light="off"/><mesh shape="sphere" size="6" color="#ff9a3c" glow air="1"/>`.
  - Rings: `<mesh shape="disc" inner="0.55" size="7"><skin width="1024" height="64">…</skin></mesh>` is flat, centred on `pos` and seen from both sides. Its picture runs from the inner edge (left) to the outer edge (right), so a `linear-gradient(90deg, …)` with clear parts (`#0000`) gives the bands and gaps. Ring and planet throw their shadows on each other.
  - Clouds: one more sphere, 1.01 times as large, with a `texture` that has clear and half clear parts, `oneside` and its own `turn`. City lights: one more sphere, 1.003 times as large, with `texture="lights.png" glow night`: `night` shows a mesh only where the sun does not shine.
- **One thing turns into another.** `<morph on="ball" to="vase" at="2s" over="0.9s"/>` in the `<world>`: the body of `#ball` flows into the body of `#vase`, and place, turn, size, colour and shine go along evenly. For a change of colour with a sharp front put a `<coat>` after it. Write both as usual, each at its own place; before the change only `#ball` is there, after it only `#vase`. Both may move: the speed goes on. It works on mesh, thing, model, text and group: box to phone, cup to bottle, a letter to an apple. A ball or a box turns into a desk lamp and holds together. Where one body is thin and the other is empty (a lamp to a bulb, a vase of flowers to a lamp) it falls into pieces on the way: `check` then says so and when. Use `join` in a new scene there.
- **A second material spreads over a thing.** `<coat on="pot" color="#e8a33c" metal="1" shine="0.9" at="1s" over="1.2s"/>` covers `#pot` from the bottom up. `way` is where it runs to (`up`, `down`, `left`, `right`, `front`, `back`), or `point="0 0.8 0.3"` is the place on the thing where it starts. `edge="#fff0b0"` lets the front glow, `ragged` (0 to 1, default 0.3) makes it uneven, `surface="wood"` gives it a pattern.
- **Words stay clear.** Two attributes keep things out of the words, and both know where the words are and when:
  - `clear="words"` on every `<shot>`, or on the `<world>` when you move the camera yourself with `camera` and `look`: the camera keeps back as far as the words need.
  - `avoid="words"` on a `<mesh>`, `<thing>`, `<group>` or `<particles>`: small things that fly about (leaves, birds, marbles, smoke) fade out just before the words and come back after them. A `<group>` fades as one.
  - `avoid="words"` on a `<set>`: what of the ready place would stand behind the words at any time (a shelf, a wall rail, a pot) is left out, with what stands on it.

  ```html
  <world light="day" camera="{3 - t*0.2} 2 9" look="0 1.4 0" clear="words">
    <set name="meadow" avoid="words"/>
    <group id="tower">…</group>
    <mesh shape="leaf" size="0.3 0.5 1" pos="{-4 + t*2} {3 - t*0.3} 1" color="#86bd4f" avoid="words"/>
  </world>
  ```

  `check` warns `words-over-3d` when something still runs into the words. It names the thing with its line in the film, the seconds and how many letters, and one or two changes with exact values. Each was tested on the whole film and frees the words without a new fault: write it as it stands. A calm wall, table, sky or background behind the words is right. Never put a solid bar behind the words or let the `<world>` start below them (`bar-over-3d`): it cuts the scene like a slide. A thing that falls past behind the words in under half a second is only a fact, as long as they stay readable. `hangs-3d` names a thing that should stand (a table, a gift) but stays still in the air; one that is meant to float needs a little movement.
- A mesh with `glow` that has some body (a lantern, a bulb, a lit sign) also lights what is around it; `light="off"` keeps it from doing so. Night and evening scenes need such lights, with their glow falling on walls, ground and faces of things.
- Keep the brief's mood. A bright, fresh or clean brief gets `light="soft"` or `day` and dark words; only a night, luxury or tech brief gets a dark world with light words. Never darken or recolour the whole world to make words readable (judges mark murky, maroon or tinted scenes down hard): move the words into clear space, or change the words' colour.
- `window` on `<world>` lets the sun in through a window that is not in the picture: its panes lie as light on the table and the wall, and all else gets only the soft light of the sky. `window` has 3 panes across and 3 high, `window="2x4"` your own number, `window="blinds"` stripes, `window="door"` one opening. One pane falls on what the first shot shows, or on `window-on="#cup"`; the side it comes from is `sun`. `window-size="3 4"` (wide, high) and `window-soft="2"` (degrees: 0.5 sharp, 8 hazy) are optional. With several things or a headline choose the size yourself: a pane about as wide as the main thing, and the window low enough that the words stand on plain wall (see the look "Morning window").
- `spot="3"` on `<world>` lights a pool of that size around the look point and lets the rest fall dark, like a studio: put a dark `plane` under the objects and their shadows land in the light. Metal and glossy things (`shine` above 0.55) reflect a studio of soft lights, so gold and chrome read as real.
- A model switches animations with a crossfade: `play="Run, Walk 6.5s"`. `speed` takes a formula, like `speed="{max(0.5, 1.4 - t*0.1)}"`, to slow a run down.
- **A person or an animal that walks:** `does="walk"` on a `<model>` or `<thing>` with bones, together with a `path`: `<thing name="character-female-c" scale="1.75" path="-3 0 0, 1 0 0" time="4s" turn does="walk"/>`. Its own legs then step under the way, two or four of them. Each foot stays where it stands, the steps get longer and quicker with the speed, and it stops when the way stops. Add `ground` for stairs and hills. It takes the place of the model's walking animation, which knows neither the way nor its speed; an animation you name in `play` keeps everything but the legs. With `turn` it finds the front of the figure by itself, and `check` says so when it can't. `check` also names a way that is too fast for the legs, with a `time` that fits, and a leg too short for a step. `motion` tells the number and length of the steps. A real step is about as long as the leg: walking is 1.2 to 1.5 units a second for a person 1.75 high. The legs of toy figures are one piece without knees, so they walk like toys.
- **It looks and it holds:** `does="walk, look #cup 2s, hold #cup 3s"`, each with the second it begins; `#cup` is the id of another thing in the same world. `look` turns the head to the thing and follows it, also while one of the two moves; a figure looks another one in the face. A second `look` changes over, `look none 5s` ends it. A head turns about 75° to the side; `check` names what lies further round. A figure without a head bone, like the cube pets, turns its whole body a little. `hold` stretches the nearer hand out in the 0.7 seconds before, takes the thing at that second and then carries it upright in front of the body, also on the way. `hold #cup` without a second has it in the hand from the start. The thing needs an id and no `falls` or movement of its own after that second. When the arm is too short, the thing stays where it is and `check` says by how much the hand misses it: let the way end nearer. Fingers do not close, one hand holds one thing, and nothing is put down yet.
- On `<world>`: `camera` and `look` (where it stands and what it looks at, both can move with t), `fov`, `orbit="8s"` (the camera circles the look point once in 8 s), `sun` (direction the light comes from), `sky` and `ground` (the soft light from above and below), `shadows="off"`, `background`, `aa` (the 3D is drawn with 2×2 samples in each pixel; `aa="3"` or `aa="4"` smooths thin rings, wires and far edges, and takes longer to draw; `aa="1"` draws fastest).
- y is up. One unit is about the size of the object you are looking at: a camera 5 to 7 units away shows a few things.
- Motion blur inside a `<world>`: `<world shutter="0.5">` blurs what moves in 3D too, and takes longer to draw. Without it 3D has none.

## JavaScript

Use it when markup alone gets long: data, loops, generated drawings, a picture that is computed for every frame.

```html
<script>
const sales = [["Mon", 32], ["Tue", 48], ["Wed", 66]];
function wave(t, frame) {
  let s = "";
  for (let i = 0; i < 24; i++) s += `<rect x="${60 + i * 40}" y="${800 - 90 * Math.sin(t * 3 + i / 2)}" width="28" height="200" rx="14" fill="#9fe3c4"/>`;
  return s;
}
</script>
<scene duration="4s">
  <script>sales.forEach(([day, v], i) => emit(`<div style="position: absolute; left: ${80 + i * 200}px; top: 300px; width: 150px; height: ${v * 4}px; background: #9fe3c4; animation: grow 0.6s ${i * 0.12}s soft both"></div>`));</script>
  <svg viewBox="0 0 1080 1080" style="position: absolute; inset: 0px"><draw js="wave"/></svg>
</scene>
```

- Films with JavaScript play in the browser player too: `embed --live` runs the scripts once and ships the finished film, and the web library can also run them itself with the page's JavaScript.
- `<script>` runs once, before the film is read. What it passes to `emit(...)` takes the place of the script, so it can write any element, part or `<thing>`. Everything it defines stays for later scripts.
- `<draw js="wave"/>` inside an `<svg>` calls `wave(t, frame)` for every frame of its scene (t in seconds from the scene start) and draws the svg shapes it returns. `for="3s"` sets another length. It takes `id`, `class`, `style`, `opacity` and `transform`.
- A drawing of hundreds of shapes: give what rests and what moves a `<draw>` each. Frames with the same answer are kept once, so `check` and `render` start sooner. `templates/recipe-in-four-steps` does this: it draws 3 to 6 ingredients from their names, cooks them in four steps and needs only your words.
- Built in: `random(i)` (the same number for the same i), `ramp(t, 1, 3)`, `mix(a, b, p)`, `clamp(x, low, high)`. `Math.random` is seeded and `Date` stands still, so a film renders the same every time. No network and no browser, and a script must finish within 10 s.
- Libraries (GSAP, d3, anime.js, React and more, saved beside the film) and scripts that change elements like in a browser, `document` and `<canvas>`: the next part.

## JavaScript libraries

- `<script src="gsap.min.js"></script>` loads a library saved in the film's folder (a browser build, like the files in npm's `dist`). `<script type="module">` can `import { animate } from "./anime.esm.min.js"`, and an import map gives names to files. Nothing loads from the web: `fetch("data.json")` reads a file next to the film.
- A script can also build and change elements like in a browser: `document.querySelector`, `createElement`, `setAttribute`, `style`, `textContent`, `innerHTML`, `append`, `getBoundingClientRect`, `<canvas>` 2D, `setTimeout`, `requestAnimationFrame`. `eachFrame((t, frame) => ...)` runs for every frame of its scene. A scene's scripts start when the scene starts, so `gsap.from("#title", { y: 80, opacity: 0 })` inside a scene plays at its start.
- Time is the film's time. The scripts run once from start to end, one step per frame, and every change is stored with its time. So any moment looks the same alone, in a full render or on another machine, and `check`, `facts` and `motion` know the elements a script made.

| Library | |
|---|---|
| d3, d3 maps with topojson, Observable Plot, GSAP (SplitText, DrawSVG, MotionPath), anime.js 3 and 4, Motion, SVG.js, Rough.js, Vivus, flubber, dagre, matter.js, simplex-noise, SplitType, Typed.js, jQuery, React 18 (browser build, `React.createElement`) | works |
| Chart.js, ECharts, p5 in 2D, Snap.svg | works partly: no shadows, blend modes, image pixels or pattern fills on a canvas, and no 3D |
| three.js and all WebGL (write a `<world>`), KaTeX, d3-cloud, textures.js, and code that waits for clicks or the network | does not |

What the page does not have stops with an error that names it, the line in the library and another way.

**Lottie.** `<lottie src="party.json" loop style="width: 60fu"/>` plays a Lottie file, `.json` or the packed `.lottie` (`speed`, `start`). Pictures inside it are drawn when they are embedded or packed in the `.lottie`. Masks that add, cut out or are turned inside out work, and so do blend modes and words, drawn in the film's font. Words that move letter by letter, 3D and expressions inside it give an error.

## Sound

```html
<film width="1080" height="1920" fps="30" voice="af_heart">
  <audio src="music.mp3" volume="0.3" loop fade-out="2s"/>
  <scene id="offer" duration="voice">
    <voice speed="0.87">Order ahead, and skip the line.</voice>
    <h1 fit="2" at="order ahead" sound="pop">Order ahead</h1>
  </scene>
</film>
```

`duration="voice"` makes the scene as long as the speech, and `at="words"` starts something when they are said, also on parts, and `until="words"` ends it. `<h1 split="voice">Order ahead</h1>` shows each word at the moment the voice says it. Use it for every main line of a film with a voice. Speakers: `af_heart`, `af_bella`, `am_michael`, `am_fenrir`, `bf_emma`, `bm_george`. Your own recording: `<voice src="me.wav" words="me.json">` with `{"words": [["Order", 0.0, 0.3]], "length": 2.4}`. Effects: `sound="pop"` on an element or `<sound name="whoosh" start="0.2s"/>`: `pop`, `tick`, `click`, `whoosh`, `swell`, `hit`, `ding`. `volume="0.2"` beside either makes it softer (0.5 is usual). The loudness of the whole film is set by itself.

**Voices in seven languages.** `<film lang="fr">`, or `<voice lang="fr">` for one line, picks the voice; `at="words"`, `split="voice"` and captions work the same in each. `en` (default), `fr`, `de`, `es`, `it`, `pt`, `nl`. Each has a woman and a man: `speaker="de-man"`; English also has `en-woman`, `en-man` (US), `gb-woman` and `gb-man` (UK). English talks fast: write `speed="0.87"` for the pace of a real reader. `postyframes voices` lists the names, where each voice comes from and its licence. Write as people write: "49,90 €", "9:30", "24.12.2026" and "15 %" are said in words, and the captions keep your digits. Give a voice whole paragraphs with commas and full stops, not loose words: it takes its pauses and its melody from them. A voice that leaves words out or says them twice is noticed and says the line again (`voice-words` when three tries do not help). All but the English ones with a `_` in their name owe a credit line, which `check` and `render` print: put it in the post or at the end. Another language: your own recording. `check` warns when the words are in another language than the voice (`voice-language`), and when words leave the screen before they are said, or a word list does not fit its recording (`voice-short`), and when the music ends before the film (`music-short`).

**Music.** `postyframes music calm piano` gives at most three free pieces (CC0, no credit) in words: tempo, brightness, how full, where it rises, which 10 and 15 seconds to use. `postyframes music get <name>` puts one beside the film with its licence (a download that breaks off is carried on by the same command) and prints the line to paste, like `<audio src="arpent.mp3" skip="33.5s" volume="0.35" fade-out="1.5s"/>`. `hear` tells how far the voice stands above it. Older pieces with a credit to give: `postyframes music older`; `check` and `render` print that credit for a film that has one.

**No network later?** A voice is downloaded once: rendering fetches what the film needs, about 1300 MB for the default English voices and about 1100 MB for all other languages together; `fetch voice en` brings every English voice, about 2400 MB. Run `postyframes fetch voice fr` (or `fetch voice` for all) and `postyframes fetch music` during setup, and `postyframes fetch object NAME` for each fetched 3D object. A server without Chinese, Japanese, Korean, Arabic, Urdu or Hindi letters: `postyframes fetch fonts ja` (zh, zh-tw, ko, ar, ur, hi). With several of them write `lang="ja"` or `lang="ur"` on the film or the element, so that each text gets its own. `PF_STORE` sets the folder, then and when films are made. `check` and all that only reads never downloads: without the voice it estimates the times (`voice-away`).

`<film sound="auto">` places the effects itself, from the movement it finds in the film: a soft whoosh where something travels in, a pop where it grows or opens, a tick where it appears, a hit where it slams, stamps or drops. Never two within 0.4 s; an element with its own `sound` keeps it.

Pictures can follow the sound. In any formula, `loud(t)`, `bass(t)`, `mid(t)` and `high(t)` give 0 to 1 for the film's own sound at that moment (music, voice and effects together; `t - 0.1` looks a little back): `<circle r="{40 + 30*bass(t)}"/>` beats with the drum. Ready-made: `<meter/>` (bars that spread from the middle), `<meter look="wave"/>`, `<meter look="ring" n="36" of="bass"/>`.

**Hear your film before you render it.** `postyframes hear film.html` works out how the finished video will sound and tells it in numbers: for each sound its start and end, loudness, pitch, how many dB it stands over everything else at that moment, and how many milliseconds it is from what happens on screen; voice over music for each second; silence; what moves with no sound; loudness (LUFS) and true peak. Every warning, here and in `check`, ends with the line that fixes it, ready to paste:

```
  4.45-5.28  hit  peak -4 dB; tone 82 Hz; 15 dB over the rest; 480 ms before #press arrives, start it 0.48 s later to meet it
Hard to hear at 3.10-4.20 s: "one sheet at a time.", only 2 dB over the rest. Write: <audio src="music.wav" loop volume="0.43"/>
```

`render` raises every film to about -14 LUFS. A film with effects only, no voice and no music, stays lower where a hit would lose more than 3 dB, down to -20: `render` and `hear` then name the hit, and the sound to make softer where that helps. `<film loud>` raises it all the same.

Change the values and run it again. A 3D part without an id is called "object 17"; give it an id to read its name. `-o sound.png` adds a picture of the sound, a second look at the same facts. `postyframes hear film.mp4 -o sound.png` does the same for a finished video or a sound file. `check` names only what is certain: `sound-clip`, `voice-under`, `sound-cut` (cut off by the end), `quiet-film`. A film without sound gets no warning.

Footage: `<video src="talk.mp4" volume="1"/>` plays with its sound; without `volume` it is silent and `check` says so (`volume="0"`: silence is meant). `until="1.3s"` ends picture and sound together. `at` only shows it: to play from there on add `start`. A second piece of the same file in one scene (when its `at` is the `until` of the piece before, they meet in a clean cut; otherwise the first fades out and the next rises in): `<video src="talk.mp4" at="1.3s" start="1.3s" skip="5.9s" volume="1"/>`, and `<captions src="talk.mp4" at="1.3s" start="1.3s" skip="5.9s"/>` for its words. A changed speed keeps the pitch of the sound. Files from phones and cameras work as they are: turned, uneven frame rate, HDR, HEVC, pixels that are not square. `facts` lists each piece: which seconds of the file are shown, and whether it sounds.

**Slow motion and speed ramps.** `speed="0.5"` is one speed for the whole clip. Points make it change: the speed, then the second at which it is reached, counted from the start of the clip (its `start`):

```html
<video src="jump.mp4" speed="1 0.8s, 0.2 1.2s, 0.2 2.4s, 1 2.8s" volume="1"/>
```

It plays normally, slows down from 0.8 to 1.2 s, stays slow until 2.4 s and is back at normal speed at 2.8 s. Speeds go from 0 to 8, `0` lets the picture stand still. The same speed twice holds it, the same second twice is a jump. Between two points the clip moves on by the average of both speeds times the seconds: `1 0s, 3 1s` has shown 2 s of the file after 1 s. So put the slow part where the moment is: `facts --at 1.5` says which second of the file is shown and at which speed, `motion` lists every stretch, and `check` says when the file runs out. The sound follows and keeps its pitch; below speed 0.1 it fades to silence. `<captions src="jump.mp4"/>` with the same `start` and `skip` follows too. Slow motion needs many pictures: film with 120 a second for speed 0.2; `motion` says when it would jump.

**Cut talking footage by its words.** `postyframes hear talk.mp4` writes what is said with times, and lists pauses, filler words and sentences said twice. Then name the words, never the seconds:

```html
<scene duration="video">
  <video src="talk.mp4" keep="First we open the box | Then we plug in .. turns green" pauses="out" punch="1.08" style="position: absolute; inset: 0px; object-fit: cover"/>
  <captions/><h1 at="turns green">Done</h1>
</scene>
```

- `keep`: the pieces in the order they play, with `|` between. `first words .. last words` is everything from one to the other. A time range works too: `5.9s-8.6s`. Said more than once: `"the box @5.9s"` takes the one nearest to that time. `I press send +0.8s` stays 0.8 s longer after the words: write it wherever the screen answers a click, else the cut comes before the answer. `pauses` leaves it alone.
- `drop="um | uh | let me start again"` takes out every place where that is said and keeps the rest. `pauses="out"` shortens every pause to 0.3 s, `pauses="0.5s"` to half a second; a piece you keep by its seconds stays whole. They work alone or together with `keep`.
- `punch="1.08"` (up to 1.15) makes the picture larger at a cut and smaller again at a later one, at least 4 s apart, so a cut looks meant. It grows around the middle: look at the face with `postyframes sheet`. The sound plays without `volume`; `volume="0"` takes it away. `words="talk.json"` uses your corrected word list.
- `duration="video"` makes the scene as long as the pieces. `<captions/>`, `at="words"` and `split="voice"` follow the cut by themselves. Never write their times down.
- Each cut is moved to the quietest point beside the word and to a whole frame. `facts` lists what stays, what is out, how quiet each cut is and how much the picture jumps. `check` says `loud-cut` when two words run together, and with which word it is quiet.
- Music goes down under footage that is cut by words or has `<captions src>` of the same file.
- `postyframes facts recording.mp4` tells what the picture of a screen recording does: `big change` (a new page), `local change` (a menu, a field, typed text) and `moving area` (a video in the app, or a page that scrolls), each with its seconds and box in % (left,top width×height), how long it then stands still, and the words said at that time. `0.4 s after "I press send": +1.0s shows it` is what to write in `keep`; the box is where the camera goes. It cannot know a click, only what the click changes, nor who scrolls or types. It leaves out the pointer, blinking and whatever is smaller than about 5% of the long side: look at the picture for those. Around a film that plays in the page, a small click result can be missing and some local changes are only a faint tint or dirt of the compression, as in a file that a chat app has made small: look at the picture there.
- A screen recording: leave `punch` out (it cuts the sides of the app) and send the `<camera>` to what is clicked, `at` the words. Give the captions their own strip under the picture, else they lie on the app's words.
- Say in words what the clip is about, on screen within the first 3 s: a title over the face, not only captions.

**Time by the beat.** With an `<audio>` that plays in the scene, times can be beats: `at="beat 1"`, `at="beat 2.5"`, `until="beat 7"`, `lands="beat 5"`, `<sound name="impact" at="beat 5"/>`, and `<scene duration="8 beats">` or `duration="2 bars"` (a bar is 4 beats; for three to a bar write `6 beats`). `beat 1` is the first beat after the scene begins, and a scene of 8 beats ends on a beat, so the next one begins on it:

```html
<film width="1080" height="1920"><audio src="music.mp3" skip="22.6s"/>
  <scene duration="4 beats"><h1 at="beat 1">Fast.</h1><h1 at="beat 3">Free.</h1></scene>
  <scene duration="2 bars"><h1 at="beat 1" style="animation: slam 0.2s">Yours.</h1></scene>
</film>
```

`facts` names the tempo, how steady it is, the second of every beat, and how many ms each cut and each first sight lies from one. When no beat is certain the film stops with the reason: write seconds or take other music. When a piece can be counted at two tempos, `<audio tempo="80">` says which.

**Music under a voice** lies 14 dB under it, whatever its `volume`. `<audio under="louder">` is 8 dB, `under="quieter"` 20 dB, or write the number: `under="10"`. `hear` measures it in the finished sound.

Captions: in a tall film they stand where the buttons of YouTube Shorts leave room (x 48 to 888, y 288 to 1248 of 1080×1920); `style="bottom: 300px"` puts them elsewhere. `<captions/>` in a scene shows what its `<voice>` says, word by word. `look="box"` (default), `plain`, `karaoke` (the spoken word lights up), `word` (one big word at a time). For a recording or a talking video: `<captions src="talk.mp4"/>`, which listens to it. Correct names it mishears: `fix="post frames: PostyFrames"`. `postyframes hear talk.mp4 -o talk.json` writes down the words.

**As a file.** `postyframes captions film.html -o film.srt` writes what is said as subtitles for YouTube, LinkedIn or Vimeo; `-o film.vtt` for a website. Our default, not a rule of these sites: at most two lines of 42 letters, broken where a sentence or a thought ends. Words you corrected with `fix` are correct there too. `render film.html -o film.mp4 --captions srt` writes it beside the video and `refresh` renews it with the video; `--languages words.csv -o out/` makes one for each language.

## Any sound you can say

Say what is heard, and the engine makes it. No file, no download, the same every time:

```html
<mesh id="crate" shape="box" lands="0.9s" sound="wooden crate"/>          every real contact: how hard, how heavy, how far, left or right
<sound at="#lid lands" make="heavy wooden lid on a table, close, dry"/>   one sound at the exact moment of something else
<div id="card" sound="soft whoosh" at="1s" motion="roll">                 follows the real speed of the card
<sound make="rain on a tin roof, far" volume="0.3"/>                      lies under the whole scene
<sound at="#menu ends" make="interface open"/>                            all interface sounds of one film are one family
```

**The words.** What happens, to what, on what, and how: `glass bottle breaks on stone`, `leather boots`, `footsteps on gravel`, `old door creaks`, `pour water`, `paper tears`, `typing`, `switch click`, `wind`, `interface success`, `glass interface tap`. `postyframes sounds` lists every action, material and thing. A number is taken as said: `3 kg`, `30 cm`, `4 m/s`, `6 m away`, `2 s`, `5 footsteps`. How: heavy, light, big, thin, hard, soft, fast, close, far, left, dry, hall, bright, muffled, loud. Words it does not know are named by `check` (`sound-words`) and left out.

**On a thing that falls** (`falls`, `lands`, `push`) one word for the material is enough. The fall gives the rest: each bounce has its own speed, a bigger crate sounds lower than a small one, sliding and rolling are heard for as long as they last, and the ground sounds like its `surface`. What you say wins over what the film says. `tyres rolling on paving stones` slaps on each stone, faster as it drives faster; on asphalt there is only the tread. It lies under a hit by itself. `sound="real"` takes even the material from the thing: its name, id or `surface`.

**On a thing that moves** a whoosh, slide, creak or cloth follows the speed that is drawn, and crosses from left to right with it. Any other sound starts with the element; on an object in a `<world>` it comes when the movement ends, so `sound="wooden door"` is heard when the door shuts.

**`at="#id lands"`** takes every cause of `guide causes`: `meets #other`, `starts`, `ends`, `#ball lands 2` for the second time, `+ 0.1s`. It works with the seven fixed names and `name=` too.

`volume` 0.5 is the natural level, on `<sound>` and beside `sound="wooden crate"`. Where music plays, success, error and chime take its key.

**One sound that matters, over the music:** write `over-music` beside it: `<sound at="6.4s" make="van door slides" over-music/>`, `<thing name="cardboard-box" sound="cardboard box on stone" over-music/>`. Music and lasting sounds like wind step back until it stands 6 dB over them, by 12 dB at most, and come back in 0.3 s. Voices never step back. A quiet sound needs a deep dip, and that is heard as a gap: `hear` names it and the volume that needs only 6 dB. Use it for one or two sounds that are seen and matter; if the music is in the way all the time, turn it down.

**Try one:** `postyframes sounds "coin on marble" -o coin.wav` tells how it was understood and what it is like to hear. `hear` lists each made sound with its weight, speed, distance and side. `check` says when nobody can hear one (`sound-masked`), when it misses its picture (`sound-late`), and when it covers a word (`sound-loud`). A volume in their advice was tested in this film: with it the sound is heard and its peak is not pressed flat. Where no volume does that, they say so. Only the loudest hit of a thing is judged, the small ones after it may be quiet. `LOST ON A PHONE` in `hear`: the sound is all bass; lay a `wooden box on wood table` on the same moment.

**Know a sound without hearing it.** `postyframes sounds clink.wav` works for any sound, wherever it comes from, also a finished film or somebody else's video (its first minute):

- loudness (sone: twice the number is twice as loud), sharpness (acum: 1 is neutral, above 2.6 can be piercing), low end (share below 200 Hz), attack, pitch, how fast each band dies away, room, and exact repeats.
- `postyframes sounds a.wav b.wav c.wav` compares them.
- It cannot tell a real recording from a made sound: this was tried on recordings by 28 people and was no better than guessing. Only an exact repeat is sure: that sound was made or looped.
- How it dies away is only told where a band falls 25 dB clear of the background. Elsewhere it says "cannot be measured".

How it was checked: loudness and sharpness against published reference signals, the loudness of noise only by the third-octave case, roughness at one point, so it comes as a word with "roughly".

**Before you have a sound:** `postyframes sounds film.html "#lid lands"` (or a second: `"2.4"`) says what a good one is like there: when it must hit, what touches what, how that sounds, free length, voice, and what sounds beside it. `--all` adds attack, brightness, ring, low end, room, the pace of the film, and what words like soft or dry would change. `--json` gives every number. Files or words after it get their reasons for and against, and the line to paste: `postyframes sounds film.html "#lid lands" a.wav "wooden lid, dry"`. For a file it also names a change that was tried and brings it closer; `-o better.wav` writes it. You choose. Nothing is chosen for you.

It gives no mark for beauty: studies of what people like disagree with each other. They support only this: louder and more sounds are more exciting, quieter and fewer are calmer. The rest is your taste. The words dull, bright, heavy, dry stand at borders the makers set, not a listening test.

These sounds are calculated, not recorded, from size, weight, hardness and contact time. How real they sound is not proven: only a few recordings were at hand to compare, and none of wood landing on wood. When a sound carries the film, let a person listen, or use a recording with `<audio>`. It makes no voices, animals, engines or music.

## Films that stay true

A number that can change belongs in a file beside the film, not in the film. `<source>` sits in `<film>` and gives it a name:

```html
<source name="price" from="prices.json" at="pro.monthly" as="$0"/>
<h1>{{price}}</h1>
<voice>Now {{price}} a month.</voice>
```

`from` is a `.json` or `.csv` file beside the film, never the web. `at` is the way to the value:

| In the file | `at` |
|---|---|
| JSON groups and lists | `pro.monthly`, `plans.0.price`, `plans[name=Pro].price` |
| CSV | `Pro.price`: the row whose first column says Pro, then the column. `[plan=Pro,region=EU].price` when that is not enough |
| first, last, all | `last.orders`, `*.orders` (joined with a comma) |

`as` writes the number: `$0` as it is in the file, `0,000 users`, `$0.00`, `0.000,00 €`. `0.000` gives 1.840 in a film with `lang="de"`. `times="100"` with `as="0%"` turns 0.42 into 42%, `round="0"` leaves whole numbers. A chart takes a whole file: `<source name="orders" from="sales.csv" at="*" as="{month}: {orders}"/>` and `<bars data="{{orders}}"/>`. `from="{{csv}}"` takes the file name from a value written in the film (`<source name="csv" value="house_a.csv"/>`), so `--set csv=house_b.csv` picks another file. A wrong path or an empty field is an error that lists the names there are; nothing is guessed. Two braces: `{price}` with one is shown as it stands, and `check` calls it an error.

Numbers in charts and counts may be written the way of the film's language: `63,5`, `1.234,5`, `1 840`, `1'840`. `1.840` alone can mean two things: with `lang="de"` on `<film>` it is 1840, otherwise 1.84, and `check` says so where it changes a chart. `check --languages` says when a version reads it differently: `1840` and `1.84` are the same in all.

`render` writes `film.said.json` beside the film: what the video says and from where. Keep it. Months later:

- `postyframes stale films/` reads every film in the folder and names the videos that no longer say what their files say (`<source>` files, and the `.js` and data files its scripts read): the old and the new value, the seconds where it is on screen or spoken, whether the film still fits, how much must be drawn. Videos made with `--data` or `--languages` count too: a changed row or a corrected translation is found. Numbers with a unit or a currency and no source are named once. It ends with 1 when something is out of date.
- `postyframes refresh films/ -o new/` makes those videos again in a new folder and draws only the changed seconds. It replaces nothing and publishes nothing. A film that would have errors is not made, and it says why.

## Many languages

Write `{{offer}}` where a text belongs and put the texts in one file, `words.csv`:

```
key,en,de,ar,ja
offer,Order now,Jetzt bestellen,اطلب الآن,今すぐ注文
```

- `postyframes check film.html --languages words.csv` checks every language and gives the room in letters: `offer  24 letters at 120 px. room for 15 letters on 1 line at 120 px, tested`. Leave a cell empty to get its room before you translate. It also tells the reading time in each language, letters no font here has, and where Japanese, Chinese and Thai break.
- `postyframes still film.html --languages words.csv --at 2 -o all.png` shows them side by side. `render … --languages words.csv -o out/` makes `film-de.mp4` and so on. `--language de` takes one.
- Arabic, Hebrew, Persian and Urdu run from the right: rows and lists turn round by themselves. What you placed with `left:` stays, so give that box `mirror="rtl"` and it changes sides. An arrow with `mirror="rtl"` is flipped. Both only in those languages. `dir="rtl"` or `"ltr"` on one element turns only that one, such as an Arabic line in an English film.
- `<h1>` to `<h3>` in Hindi, Arabic and Urdu get more room between lines, and no tight letters. Your own `line-height` still counts.
- `split="words"` knows the words of Chinese, Japanese and Thai, and `split="letters"` keeps joined Arabic letters together.
- Korean headlines break only between words. For other Korean lines write `style="word-break: keep-all"`.
- The built-in voices speak English, French, German, Spanish, Italian, Portuguese and Dutch: each of these languages gets its own by itself. Numbers, prices and times in its `<voice>` are said in words. Any other language needs a recording: a row `voice,,,ar.wav,ja.wav` and `<voice src="{{voice|}}">Order now.</voice>`.
- It never judges a translation. Ask someone who speaks the language.

## CSS that works

As in a browser: flex, grid, `position`, sizes, `overflow: hidden`, borders, `box-shadow` (`inset` too), `outline`, `mix-blend-mode` (light leak: a drifting `screen` gradient), `vertical-align: super` (`sub`, `middle`, `top`, `0.3em`; the line grows), all text properties, `font: 700 40px/1.1 Inter`. `background`: colours, `url(a.png) center / cover`, `background-size: 40px 40px` (tiles), `linear-gradient`, `conic-gradient(from 90deg, …)`, `radial-gradient` (`75% 60% at 50% 40%` or `circle 300px at top` sets its size), stripes: `repeating-linear-gradient(45deg, #000 0 20px, #fff 0 40px)`, `background-clip: text`. `filter: blur()` and `drop-shadow()`, `clip-path: inset()`, `circle()`, `ellipse()`, `polygon()`, gradient `mask-image`, `backdrop-filter: blur(30px)` (frosted glass: thin light border). `rotate`, `scale`, `translate` alone or in `@keyframes`. `transition` does nothing: use `animation`. Units `px % em rem vw vh vmin vmax fu`. `var()`, `calc()`, `clamp()`. `::before` with `content`.

Fonts inside: Inter (default), Bricolage Grotesque, Instrument Serif, JetBrains Mono. Others: a `fonts` folder beside the film. `<pre>` keeps breaks and spaces; `<code>`, `<kbd>` are fixed-width. `<hr>`, `<button>`, `<dl>`, `<sub>`, `<sup>`, `<table>` work. `<film grain="2">` adds grain. `film { background: transparent }` with `-o film.webm` (web) or `film.mov` (editors) is see-through. Anything unknown gives an error with its line, an attribute that does nothing is named (`data-…` is yours).

`--size 1080x1080` on any command gives the film another shape. Use `fu` then, and `[data-shape="wide"] .card { ... }` (`tall`, `square`, `wide`).

## Good films

Before you write, answer in one line each: what is the one object of this film, what does each fact look like, and what is the last picture?

**Pictures, one after another**
- Give every idea its own full picture: one line of words and one drawing that shows it. 2 to 4 seconds each, then the next. Do not pile up facts until the frame is full.
- A short film has three to five pictures. They differ clearly: white, then a full ground in the accent, then white again; a drawing, then one giant number, then a drawing.
- Join them. Carry the object over (`join`), let a circle open out of the thing the eye is on (`enter="open #button 0.5s"`), push on like a feed (`enter="push up"`), or wipe. Change the kind of change within a film. Never fade one slide into the next.
- A how-to, or a thing that changes, keeps one object through all pictures, with `join`. Between two pictures something about it has changed.
- Frame 0 is already a picture: the main object is there at 0 s, large and sharp, without an entrance. Words come in the order and at the moments the brief gives: never pull a later word to the start to fill the first frame.
- One stage, when the eye must travel: steps in a row, a route, a chart that turns into something else are ONE scene. Everything stays where it is, and one thing after another lights up, moves (`path`), changes shape, while `<camera>` goes from one to the next. Start a new scene only when the whole picture has to change. Swapping panels where a ring should travel reads as slides.
- No moment shows only a drawing with no words for longer than a second.
- What the brief says moves, moves that way: slams use `slam` and `<camera shake>`, numbers count up, lines draw themselves (`draw`), a thing that becomes another morphs.
- A word is never broken over two lines. A giant word that does not fit gets a smaller size or `fit="1"`, or is turned a quarter to run along the long side.
- A label that is replaced is pushed off by the next one (`enter="push"`, or the two move together). It does not fade out.
- The close is the largest picture of the film. Use `<ending name="Brand" line="What to do." font="film"> the film's main drawing </ending>` in a scene of its own (2 s or more): it sets the drawing large, the name edge to edge and the line under it, in any frame shape, and keeps it gently moving. `style="font-size: 216px"` on it sets the name, and the drawing takes what is left. Build your own close only when the brief describes one.

**Size and place**
- The line of words: 1 to 3 short lines at the top or in the middle, 120 to 190 px on a 1080 px wide film, tight (`letter-spacing: -0.04em`, `line-height: 1`). Colour the one word that matters.
- The drawing: 700 to 1,000 px wide, half of the frame or more, in the middle of what is left. If half the height is empty, draw it larger.
- One giant thing in a film: a number or price of 400 px, alone on a full ground, with a drawing under it that grows with it.
- Labels look good at 56 px, never under 44 px. Few of them.
- Leave half a line between two texts, and 60 px between a text and a drawing. Texts never cross each other or a drawing. Never squeeze a line in at the bottom.
- In a wide film the words stand on one side and the drawing on the other, each near half of the width. Show one line at a time there too, at 110 px or more: never a list of small lines that grows beside one fixed drawing.
- The numbered steps of a "how it works" are main lines, not captions: 88 px or more, right next to what they explain.

**Drawings**
- Draw the thing itself, in the way a poster would: flat, large, 10 to 60 shapes, two or three tones of each colour, with the small parts that make it real (a seam, a handle, a screw). Draw things as they are in life: the inside is inside, what lies behind is hidden, hands of a clock show the time you name.
- Show how it works, not only that it is there: things fall, fill, turn, sort, open, connect. The drawing does what the words say, at that moment. If it stands still while the words change, it is only decoration.
- An `<icon>` is for side marks. Each picture must show its own line.
- Something always moves, at least slowly. One movement leads. `camera="1.07"` on a scene is the cheapest way: the whole picture pushes in slowly while it holds.
- When one picture holds several things (steps, cards, a map), lay them all out large and let the `<camera>` go from one to the next as the words name them. That is one scene, not four.
- The ground is plain: one colour. No glow, rings, rays or dots behind a drawing, they make it look cheap.

**Words, numbers, time**
- Lines are short, like a person speaks. Words that arrive one by one (`split="words"`, stagger 0.12 s to 0.2 s) feel spoken.
- Reading time is 0.35 s plus 0.2 s a word, after the last word has arrived.
- A number that grows does so together with the drawing that shows it, from the same value.
- One typeface in two weights, or a second one for one small part. One accent colour for what matters.

**The close**
- It has a picture to itself for 2 s or more: the name very large, one line under it, maybe the mark or the object, in the middle with a lot of air. Everything else is gone. `ending` does this in one line.

Mark purely visual things with `decorative`, so `check` ignores them. Two films must not look alike: change the palette, the typeface, the layout and the order.

## Several machines

A film is drawn in pieces of one second, numbered from 0. Any machine with the same release of `postyframes` and with `ffmpeg` can draw pieces: there is no browser to set up. The result is the same as from one machine, frame by frame and in the sound, when the machines have the same kind of processor and the same ffmpeg. Keep the parts of one film on one kind of processor, all Intel (or AMD) or all ARM: a mix is not tested. How many cores each has does not matter. A `<world>` drawn on one Mac alone uses its graphics chip and can differ by a shade: `PF_DRAW=processor` gives the same picture.

**Does it pay?** Before a film is shared, its work is measured and printed in seconds of one processor core, with the heaviest piece. `pack` prints it too. Under about 5 s of work, render on one computer. Measured with several servers of 3 cores each on one busy computer, without a real network between them, so take the ratios and not the seconds: a flat film with 4 s of work took 29 s alone, 26 s on two machines and 22 s on three; a 3D film with 29 s of work took 277 s alone, 164 s on two and 115 s on three.

**Machines that wait for work.** On each: `PF_TOKEN=<secret> postyframes serve --listen 0.0.0.0:7500`. Then, where the film is, with the same `PF_TOKEN`:

```
postyframes machines render1,render2
postyframes render film.html -o film.mp4 --on here,render1,render2
postyframes render film.html --data people.csv -o "out/{name}.mp4" --on render1,render2
```

`here` is this computer. Pieces are shared by measured work, not by length. A machine that dies or is slow loses its pieces to the others. If all of them are gone, the finished pieces stay and the same command goes on from there. With `--data` or `--languages`, pieces that several versions share are drawn once. It prints how many pieces are drawn, who has how many and about how many seconds are left; `--json` prints one summary at the end.

Safety: `serve` alone listens only to its own computer. For anything else it wants a token of 24 or more characters (`openssl rand -hex 32`, in `PF_TOKEN` or a file with `--token-file`). Its connection is not encrypted: keep it in a private network (WireGuard, Tailscale, an SSH tunnel) or behind a proxy with TLS and use `--on https://render.example.com`. Never open it to the internet. A film is code: give the token only to those who may use the machine. Scripts in a film reach no network, and a job sees only the files of its own pack, and there are limits: `--max-mb`, `--max-length`, `--max-minutes`, `--jobs`, `--max-waiting`, `--max-disk`. Films leave the machine an hour after their last use.

**Machines that share nothing** (CI, cloud tasks, a friend's laptop):

```
postyframes pack film.html -o film.pack            the film and everything it uses: pictures, fonts, voice, sound
postyframes part film.pack --part 1/4 -o 1.part    on each machine its share, equal in work
postyframes join film.pack *.part -o film.mp4      checks film, version and every piece, then joins
```

A missing or damaged part is named with the command that draws it again, like `postyframes part film.pack --pieces 3,7-9 -o more.part`. `join --fill` draws it on the spot. `part` and `join` take several packs, so `pack film.html --data people.csv -o packs` and then four parts of `packs/*.pack` make a hundred versions on four machines. `postyframes stale` knows the videos that `render` made, with or without `--on`, not those of `join`.

**Recipes** in the repository: `.github/workflows/parts.yml` renders a film on several GitHub machines and gives the MP4 as an artifact (free for public repositories); copy it into your own repository. `recipes/compose.yml` runs the render server in Docker. `recipes/task.sh` draws the share of one numbered task (Cloud Run Jobs, AWS Batch, Kubernetes jobs). Its share and join are tested, on no cloud yet.

Several agents can write one film: each writes a file with its own `<style>` and `<scene>`, and the film lists them, `<scene src="hook.html"/> <scene src="proof.html"/>`. `check` then looks at the whole film, the handovers between the files included.
