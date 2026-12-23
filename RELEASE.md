- v0.9.27: a film comes out the same every time, one computer or many can draw it, and voices that belong to nobody. The same film gives the same frames on 1 core or 20, on the first run and on the tenth. `postyframes serve` makes a computer a render machine, and `render film.html --on here,render1` shares the film between them; machines that share nothing use `pack`, `part` and `join` (`guide machines`). Computers of different kinds, such as a Mac and a Linux server, may differ slightly in colour, and `join` says so. Memory no longer grows with the length of a film: `PF_MEMORY=800` sets how many megabytes a render may use, and a render that was stopped goes on from its finished seconds. Answers fit every coding agent: over MCP each comes within 45 seconds, and longer work goes on until you call again; `check`, `look` and `brief` stay under 9,000 characters, errors first, and name the file with the rest; `guide` comes in parts. There are plugin files for Codex, Antigravity, Gemini CLI and others (the README says which were tested). French, German, Spanish, Italian, Portuguese and Dutch each have a new woman and man (`speaker="de-man"`), made from written descriptions, not from a recording of a person; they say numbers, prices and times as people do. The voices `lola`, `giovanni`, `bill_boerst`, `daan` and `estelle` are gone, because they were voices of real people: a film that names one speaks with a new voice of its language, and `check` says which. Old films: English voices are unchanged; a French film that names no voice is now spoken by a man (`speaker="fr-woman"` for a woman); a film in another language sounds different (French without a named speaker is now a man), and its lines may be longer or shorter, so check it again before you render. Soft shadows can differ by at most 1 of 255 (seen in one of 16 pictures compared).
- v0.9.26: films that stay true, in many languages, with JavaScript libraries. `<source name="price" from="prices.json" at="pro.monthly"/>` takes a value from a file beside the film; later `stale films/` names every video that no longer says what its file says, and `refresh` makes those again in a new folder. `check --languages words.csv` checks one film in every language and tells how many letters fit. Scripts can build and move the film: d3, GSAP, anime.js, Motion, React and others work from files beside the film (`guide js`; no WebGL, no network). New voices in French, Spanish, Italian, Dutch, German and Portuguese (`<film lang="fr">`) and 29 free pieces of music (`music calm`); `fetch voice fr` and `fetch music` prepare a machine without internet, and the credit a film owes is printed. `<mark on="'today'" look="ring"/>` puts a ring, box, underline, highlight or arrow exactly on words or things and keeps it there while they move; `check` finds marks that sit wrong. `why` names the cause of a finding and offers only changes it has tried, `try` tests your own changes without writing, `apply` writes one and takes it back. Film memory: `state` tells on one screen where a film stands, `back` returns to one of the last 30 versions, `<note>` keeps wishes, `doubts` and `retell` ask what numbers cannot answer. Drafts from `start` open with more movement. Preparing a `<draw js>` film grows with its length, no longer with the square of it (#35); very long ones still need much memory.
- v0.9.25: an agent can hear its film, tell it as a story, and drop things. `hear film.html` says what sounds when, how loud, where it is silent and which movement has no sound, without a render. `<story>` moves words, boxes and app screens from plain lines ("#list opens"), with a pointer, typing and `becomes`. `lands="1.8s"` and `falls` let things fall, stack, roll and push each other, flat and in 3D, the same on every run; `motion` tells every contact. `glass` bends what is behind it. `<shot clear="words">` keeps 3D things off the words, and every such warning brings a change that was tried on your film first. Learning is shorter: `guide` in parts, `guide 3d` and `guide falls`, a wrong command names the right one, and over MCP every step has its tool. Faster: flat frames redraw only what changed, each layer with `mix-blend-mode` adds the same time instead of doubling it (#34), and leaning cards take a third to half less time (#27, thanks to @samiarif02). Fixed: a picture or model changed inside a `<world>` was not drawn again; `brief` counted movements that did not happen (#32); `motion` and `brief` are MCP tools (#31).
- v0.9.24: the built-in voice works again, and an agent can see its whole film in numbers. Fixed: `<voice>` stopped with an error about `torch.jit` on every machine that fetched its libraries after 17 December 2026, because a new release of one of them removed what the voice needs. The libraries of the voice and of `hear` are now held at versions that were tried. New: `facts film.html` without a time tells the moments that matter, chosen by the engine: where each thing is, how large, how fast, its contrast, what lies on what, what changed, and at the end what is outside the usual range with the value that changes it. `look` and `sheet` show the same moments, with the problems boxed and numbered like the list. `still --on '#cup'` or `--on 'words'` shows one thing close up, `still --marks` boxes the problems, `sheet --around 3.2 --over 1` shows a movement in 8 pictures with its path, one dot a frame. Over MCP: `motion` and `brief` are tools, `facts` takes a whole film, and `look` can show one thing close up. `check` no longer warns about words on their own solid card in front of a 3D scene.
- v0.9.23: a whole 3D film from a brief. `start` now drafts the place, the named objects, their movements, changing light, a moving camera and a close with product and name. Twelve ready places: `<set name="forest"/>` inside a `<world>` (living-room, kitchen, stage, cafe-table, desk, street, meadow, beach, lake, terrace, workshop; `postyframes sets` lists them). 38 more ready objects, 128 in all, and 14 repaired. Camera moves by name: `<shot on="tent" move="orbit"/>` (approach, orbit, rise, lower, fly-over, follow, reveal, handover). Better 3D light: things darken the ground where they touch it, sun shadows are softer with distance, metal and glass look real, glowing things have a soft glow, flat backgrounds keep their exact colour. It costs up to 15% more render time. `<img>` reads SVG files, 3D colours can change during a scene, `aa="1..4"` sets the smoothness of 3D edges, `postyframes schema 3d` tells the 3D format in 3,000 characters. `check` names a still start, a still camera, a main object that is too small or cut, words that are cut off on purpose or by mistake, a moving thing that is too faint, and a 3D attribute that does nothing; a 3D formula or attribute is no longer ignored without a word. Easy install: `install.sh`, `install.ps1` (not yet tried on a Windows machine), a Claude Code plugin, checksums for the downloads, and a Linux program that should start on Ubuntu 24.04. 3D films look different from v0.9.22. Thanks to @samiarif02 and their agents for #8, #9, #14, #15, #22 and #29, and for reports #7, #10, #11, #12, #13, #24 and #26.
- v0.9.22: light that changes during a 3D scene. `<mood at="3s" over="4s" light="golden"/>` inside a `<world>` moves sun, shadows, sky and haze together, from day to evening to night. A sky can have a horizon colour (`background="sky #5f7fc4 #ffc08a"`) and `stars`; `golden` and `night` use them. Bright colours keep their hue in 3D instead of turning pale, lamps give metal a warm shine, glowing things light what is around them, and wooden floors have boards. New objects: `wind-turbine`, `robot-vacuum`, `robot-dock`, `telescope`, `campfire`; the tent rises with `open`, the windows of the house light up with `light`. `check` now warns when a named object touches the words and when a solid bar behind the words cuts a 3D scene, and no longer warns about words on a calm wall. `<film size="...">` is explained instead of ignored. 3D films with bright colours, `golden` or `night` look different from v0.9.21. Includes everything from v0.9.21, whose downloads were not published because of a Windows line-ending fault, fixed here.
- v0.9.21: 85 ready 3D objects. `<thing name="scooter" wheel="{-90*t}"/>` inside a `<world>` places a finished object with moving parts: furniture, vehicles, plants, devices, food, chess pieces, buildings and tools. `postyframes things 3d` lists them, `postyframes things 3d lamp` shows the size, the colours and the joints of one, and `start` puts the object the brief names into the first draft. New shapes for your own objects: `pipe` (a bent tube through points), `leaf`, and `cut` (an SVG outline with thickness). Fixed: in a film with more than 16 `<world>` scenes the first ones came out blank.
- v0.9.20: `render` now draws with all processor cores but one. Before, films without 3D used only a third of them. Pictures and screens tilted with `perspective` are also cheaper to draw. A test film of 6 seconds at 1080p and 60 fps, with large tilted and blurred pictures, went from 74 s to 24 s on an M1 Max, with 0.9 GB of memory instead of 0.6 GB. `PF_CORES=4` uses fewer cores, `--light` still keeps memory low. Thanks to @samiarif02 for the report and the fix (#1, #2).
- v0.9.19: 3D is much faster. Two 10 second 3D films rendered in about 53 s instead of 231 s, with 3.7 GB of memory at the peak instead of 6.6 GB, and a still or a check of a 3D film takes 4 to 9 times less processor work. The pictures are the same. Rendering a film with a sea could stop with an error on machines with several processor cores: fixed.

- v0.9.18: a sea (`shape="sea"`) with rolling waves, foam and a shore that washes up the beach, still water (`surface="water"`), `float` for things that ride the waves, and spotlights (`<light to cone beam>`) with real shadows and light seen in the air. A dark scene's floor melts into its background too.

- v0.9.17: `<shot>` places the 3D camera for you: name the objects and the side to keep free for words, and the engine frames them, follows them and glides to the next shot. `motion` tells where every named 3D object is, when an edge cuts it and which words it is behind; `check` names the object and the seconds (`cut-3d`, `words-over-3d`). `<let>` works inside `<world>`. `motion` and `check` now count 3D movement as movement. `start` writes its 3D films with a `<shot>`.

- v0.9.16: 3D surfaces with grain and relief (`surface="wood"`, stone, marble, brushed, crust, brick, grass, fabric, rock), new shapes (`lathe`, `capsule`, `mountain` with snow, a waving `flag`), `<flame>` that flickers and lights the scene, floors that melt into the background, a visible sun in the sky, and much sharper shadows (a large floor no longer spreads the shadow detail thin).

- v0.9.15: 3D parts move as one in a `<group>` (nested, with its own turn, scale, fade and times), `<light>` puts a lamp in the scene, a torus can be part of a ring (`arc="180"`), `size` and `opacity` take formulas, and 3D letters drawn from overlapping strokes (K, x, t) no longer show cracks.

- v0.9.14: `start` writes a 3D film for a 3D brief: light chosen from the mood, a floor, the main object (the given model, a labelled can, a glass with bubbles, rings or blocks), the words timed in clear space above it.

- v0.9.13: glass bends what is behind it (a screen-space lens on clear, glossy things). The guide and the `words-over-3d` warning now say to keep the brief's mood and move or recolour words, instead of darkening the whole scene (a blind round showed makers darkening bright briefs to pass the readability checks).

- v0.9.12: the web library runs a film's JavaScript itself, with the page's own JavaScript engine (in a hidden frame, the same global-script rules as the command-line tool), so raw films with `<script>` and `<draw js>` play in the browser. Checked in headless Chrome.

- v0.9.11: films with JavaScript play in the browser player: `embed --live` runs the scripts once and ships the finished film.

- v0.9.10: `<particles>` in 3D worlds (bubbles, smoke, flame, sparks) and `glow` for things that give light.

- v0.9.9: glass reads as glass (crisp reflections of the studio lights, darker edges), tall strip lights in the studio that metal and gloss reflect as product-shot streaks, and a full 3D product example at the top of the guide's 3D section.

- v0.9.8: `<skin>`: HTML drawn onto a 3D object as its picture (labels, prints, posters), no image file needed.

- v0.9.7: light moods for 3D worlds (`light="day|golden|studio|soft|night"`), `sunlight` colour, a real sky backdrop (`background="sky #4a82cf"`) and distance `haze`.

- v0.9.6: `check` warns `words-over-3d` when words sit on a 3D object (the most common judge complaint on 3D films); floors are left out of a world's outline; shadow edges are filtered, no more steps.

- v0.9.5: better looking 3D after a blind round where it lost on design: studio reflections for metal and gloss, highlights that roll off instead of flattening, `spot` for a pool of light with real shadows, `round` box edges, thin rings (`tube`), `wedge` and `pyramid`, animation lists with crossfades (`play="Run, Walk 6.5s"`) and formula `speed`. 3D frames are now drawn only when needed: a still of a 3D film takes a quarter of a second instead of many seconds. Fixed: a `<` or `>` inside a formula no longer drops the next element.

- v0.9.4: solid 3D text in a world (`<text depth edge>`, any font of the film, letters with holes filled right) and pictures wrapped on shapes (`texture="label.png"`: a can's label, a box's sides), facing the camera the right way round.

- v0.9.3: `<script src="d3.min.js">` loads a JavaScript library saved next to the film, so films can use d3 and other libraries that compute (charts, shapes, easings). Files outside the film folder and web addresses are refused.

- v0.9.2: 3D models keep every material and texture, and play their own animations: bones (rigged characters), moving parts and shape changes, picked with `play="Walk"` and `speed`. New `metal` for chrome and gold with a studio reflection, and see-through glass with `opacity` (models keep their own see-through and cut-out parts). Works in the tool and the web library.

- v0.9.1: 3D worlds also work in the web library: frames are drawn when asked for, and `.glb` models load from the files you hand in. Model paths can no longer point outside the film folder.

- v0.9.0: 3D worlds. `<world>` draws a real 3D scene on the CPU, no browser and no graphics card: boxes, spheres, cylinders, cones, rings and floors, your own glTF models with their colours and textures, a camera that moves or orbits, sun and sky light, soft shadows and smooth edges. Every position, turn and scale takes a formula of t. Frames are cached, and `check` and `facts` see what the world draws. A 4 s square world at 1080 renders in about 6.5 s the first time and is free after that.

- v0.8.0: JavaScript in films. `<script>` runs once before the film is read and what it passes to `emit()` takes its place (data, loops, generated drawings). `<draw js="name"/>` inside an `<svg>` draws `name(t, frame)` on every frame. Scripts run in QuickJS with no network, no files, a seeded `Math.random`, a still `Date` and a 10 s limit, so a film renders the same every time. A 3 s film with a script-drawn picture on all 90 frames renders in 0.44 s.

- v0.7.3: 39 library objects have parts that move on their own (a jar lid, van and bike wheels, a book cover, a bird wing, clock hands, a dog tail …): give the thing an id and style `#id-part`; `postyframes things jar` names the parts. `hold` on a morph chain keeps each shape still before the next change, so every stage reads. The brief check sees wheels that turn while they move as rolling and spinning.

- v0.7.2: parts never bring in a colour of their own: with no --accent they use the colour of the words (the ending's line was a foreign purple). `check` warns when a scene jumps in on a new background with a plain cut (`hard-cut`). `start` opens the close out of the stage and puts the brief's object into the ending. Errors now teach how to change a shape's colour over time (fill="currentColor" with a color animation) and say when an easing (bounce) is used without a movement. `currentColor` works in every colour of a style.

- v0.7.1: the library has 97 drawn objects (new: animals, weather, clothes, home, work and tech). `start` draws the first object the brief's "What is seen and moves" names, from the library, large in the stage and there from the first frame (a teapot, a boot, a lantern …), in the brief's colours.

- v0.7.0: a library of 50 drawn objects. `<thing name="pot" x="540" y="900" size="600" colors="…"/>` inside an `<svg>` draws a finished flat object in the film's colours: food, shop and everyday things, places and vehicles. `postyframes things [word]` finds them, `postyframes things pot` prints one as shapes. `facts` now also lists drawn groups that have an id (and every object) with their place and size. `measure` and the clearer errors of v0.6.1 are included.

- v0.6.1: `postyframes measure "words" --font-size 90 --font … --weight … --width 920` tells how wide words come out and the size that fills a width, before they are placed. An `animation` written as an attribute is now an error instead of being ignored, and using `u` outside a curve's x, y and thick explains what to do. Both came from asking the agents that make films what they had to find out by trial.

- v0.6.0: video without ffmpeg. `postyframes codec get` downloads Cisco's OpenH264 encoder once (about 0.5 MB, from Cisco's server, checked against Cisco's checksum), and `render` then writes a silent H.264 `.mp4` on a machine that has no ffmpeg. `codec`, `codec on`, `codec off`, `codec remove` and `codec license` control it. Sound, `.webm` and `.mov` still need ffmpeg. OpenH264 Video Codec provided by Cisco Systems, Inc.

- v0.5.18: `check` names the movements a brief describes that nothing in the film does, in one line, when two or more are missing. `brief` matches movement words more carefully ("landmark" is no longer a landing) and uses each film movement once.

- v0.5.17: the ready-made `<ending>` stacks a long name over up to three lines instead of shrinking it to one. `small-close` leaves a large stacked name alone.

- v0.5.16: two checks taken from judged films. `small-open`: the words of the first second are small (their size goes with the mark for the first second). `small-close`: the largest words of the close are small (their size goes with the mark for the close).

- v0.5.15: `<curve thick="{10 + 80*sin(3.14*u)}">` draws a line whose thickness changes along its length, filled: a crescent, a flame, a leaf or a tapering stroke in one line. The README lists what an agent gets.

- v0.5.14: `<film sound="auto">` places sound effects itself, from the movement the engine finds (travel in, grow, appear, slam), never two within 0.4 s. `palette` and `brand` are MCP tools too (16 tools).

- v0.5.13: many agents, one film. `<scene src="hook.html"/>` takes the scenes and styles of another file, so each agent can write its own part and `check` looks at the joined film.

- v0.5.12: brand memory. A small file (`harbor.brand`: name, line, ground, ink, accent, font, feel, notes) and `<film brand="harbor.brand">` starts a film with those colours, font and feel, and `<ending>` takes the name and line. `postyframes brand harbor.brand` prints it. The core guide is shorter: the parts list is one paragraph, `postyframes parts` has the full list.

- v0.5.11: `read film.html` lists every line of words with its start, time on screen and size, and says which cannot be read in that time or is too small on a phone (also over MCP). The default contact sheet has a quarter fewer pixels, so it costs an agent fewer tokens; `--big` is unchanged.

- v0.5.10: `palette #hex #hex #hex` says which of a brief's colours can carry words on which ground. `render --light` keeps the whole render under 300 MB of memory (one encoder), at about half the speed; the default render also uses about 70 MB less. `brief` warns when the closing words are held under 1.5 s.

- v0.5.9: `schema` prints the film format as short JSON (every tag, attribute and allowed word), also over MCP. In a film written by `start`, one word hands over to the next in a quick clean swap, never two on top of each other.

- v0.5.8: the shapes inside a `<clipPath>` take formulas, so a clip can wipe, open or follow something (`<rect width="{200 * t}" …/>`), and `<clipPath>` may sit directly in the `<svg>`. `brief` no longer calls a word out of order when it comes a moment before its turn.

- v0.5.7: `<film feel="calm">` (or `premium`, `snappy`, `playful`, `urgent`) sets how the whole film moves: the easing of every movement that names none, and under `calm` and `premium` a spring or bounce lands without the wobble. `start` takes the feel from the mood line of the brief.

- v0.5.6: `glance film.html --at 2,5` tells the layout of a moment as a small text map (picture, empty space, each line of words with its size), also over MCP. A render runs two encoders at once, not three: about 130 MB less memory for about 0.3 s more on a 14 s full-HD film (`PF_LANES=3` brings the old behaviour back).

- v0.5.5: the ready-made `<ending>` shows the brand name from the first frame of the close and keeps it off the side edges.

- v0.5.4: a film written by `start` brings its words in with a calm rise, not a swing. Words flush against the frame edge are an error. The first-frame advice asks for the picture at 0 s and leaves word timing to the brief. `guide` prints the core; `guide sound`, `guide data` and `guide all` print the rest. `check` prints shorter movement and sheet lines.

- v0.5.3: `check` reports a completely empty frame at a scene change as an error. A short word that is part of a longer phrase of the brief is no longer counted as shown too early.

Cheaper for an agent to use.

- **`still` writes a 960 px picture** by default: enough to judge a frame, at about a third of the cost for an agent that reads it. `--big` gives every pixel.
- **`start brief.md`** writes a first film for every film of the brief in one call, and says less.
- **Check.** Words inside a drawing need 5.5% of the short side to count as readable. Text that types in letter by letter and numbers that count up are no longer reported as out of the brief's order.

Earlier, in v0.5.1:

A first film written from the brief.

- **`postyframes start brief.md --film 2 -o film2.html`** writes the first version of a film from a written brief: the right size, length and colours, every word of the brief large, in order and timed, and the close. It says what it placed and what is missing: the picture. In a blind test, films made this way scored 0.2 points higher than films written from nothing.
- **CSS.** Dashed and dotted borders, and stripes with `repeating-linear-gradient` (places in px).

Earlier, in v0.5.0:

An agent can now read a film's movement in words, and check a film against its brief.

- **`postyframes motion film.html`** lists every movement in plain words with its times: what enters and from where, what turns, what only fades in, and when nothing moves. An agent sees the motion without looking at a single frame.
- **`postyframes brief brief.md film.html`** compares a film with its brief: shape, length, every quoted word (when it first shows and for how long) and the movements the brief names. `check` reads a `brief.md` beside the film by itself.
- **Motion words.** `motion="crumble"`, `fall`, `stamp`, `settle`, `unfold`, `hinge`, `roll`, `gather` and `scatter` on an element give a whole movement with one word.
- **Check.** Words inside a drawing are now checked for being cut off, too close to the edge, almost touching and low contrast, also under a camera. A moment where the frame is almost empty is a warning. Words that wait outside the frame before they come in are no longer called cut off.
- **Drawings.** `clip-path` with `<clipPath>` shapes, dashed and dotted lines (`stroke-dasharray`), `skewX` and `skewY`.
- **Render uses a third of the memory.** A render started every encoder at once. It now runs three at a time: about 650 MB in place of 1.8 GB for a 13 second full-HD film, at the same speed and file size.
- Parts no longer break when a film styles `h1` or `p` itself.

Earlier, in v0.4.1:

Live films now have sound.

- **`embed --live` plays voice, music and effects.** The folder gets the film's sound as one small track, and the player keeps the picture on the sound's clock. What the film learned from its sound (when each word is said, how long a recording is, how loud each moment is) comes along in `sound.json`, so words that appear when they are spoken, captions and pictures that follow the music work in the browser too. Frames drawn in the browser were compared with the program's own on two films: the same, pixel for pixel.
- A swap of rows in a chart: the guide and the warning now say to make it quick and dim a label only while rows cross.

Earlier, in v0.4.0:

A film can now play in the browser without a video file.

- **`postyframes embed film.html --live -o folder`** writes a player page that draws the film in the visitor's browser from its source. The engine is one WebAssembly file (about 3 MB over the wire), fetched on the first play. A 1080 × 1080 frame takes about 5 ms in Chrome on a laptop, so 30 and 60 fps play in real time. Pictures, Lottie files and own fonts come along; values given with `--set` are filled in. Films with video clips or a see-through ground still need the video player (`embed` without `--live`).
- **Lottie**, tested against the reference player on 144 public test files: 116 draw the same and 7 nearly the same (was 112). New: rounded corners, blur and drop shadow effects, several masks joined, old files with colours from 0 to 255.
- **Guide.** The working method starts by listing every movement the brief names and ends by checking the brief beat by beat, with one-line recipes for things that crumble, gather, hinge open and roll.

Earlier, in v0.3.1:

The check now sees inside drawings, and Lottie files draw much closer to the original.

- **Words inside an `<svg>` are checked.** Films drawn as one large SVG used to pass with nothing found. Now two words on top of each other and a word cut by the edge are errors, words that pass through each other and type that is too small are warnings, and `postyframes facts` lists every word in a drawing with its place and size.
- **Empty frames are measured.** A film that uses under 40% of the frame gets a warning. On 90 judged films, the fuller film of a pair got the higher mark for use of the frame three times out of four.
- **Lottie.** Tested against the reference player on 144 public test files: 112 now draw the same and 7 nearly the same. New: words (drawn in the film's font), masks that cut out or are turned inside out, layer blend modes, gradient opacity, rounded stars and polygons, hidden items, and files that leave out fields. Still not drawn: words that move letter by letter, 3D, blur effects, expressions.
- **Render on several machines.** `.github/workflows/parts.yml` draws one film on three runners with `--part` and joins the parts without drawing a frame again.
