# What people notice in a film, and how an agent can know it first

For [issue 160](https://github.com/xhusnain/postyframes/issues/160). State: 26 December 2026, PostyFrames 0.9.34.

**Done:** part 1, three films made and logged. Part 2, what studies and practitioners say, each source opened. Part 4, two proposals, each with a test that can kill it, and one idea that failed.
**Next:** part 3 with ten real people, by somebody who can ask them. The plan is at the end. Then keep or drop proposal 1.
**Open questions:** no person has watched these films. Does it help when written words and picture match, as it does for spoken words? Is a line without any change in the picture a fault for a viewer, or only for me?

## Part 1: three films, one maker

One agent (Claude Opus 5.6) made three films from [three briefs](what-people-notice/brief.md) with the program's own help: [a product](what-people-notice/product.html), [a story](what-people-notice/story.html), [a launch](what-people-notice/launch.html). The brands are invented. These are **notes from work, not a measurement**: one maker, three films, no viewer. The maker knew issues 146 to 149 beforehand and had read `docs/knowledge`, so this is not a test of a newcomer.

The story film uses a free piece of music that is not in this folder: `postyframes music get pond` beside the film. Credit: "Pond" by Rafael Krux.

The films here are the second versions. The first versions are not kept, so the faults below can only be read, not run again.

### Step by step

| Step | Learned | Guessed, or wrong |
|---|---|---|
| `guide`, parts 1 to 3, `sound`, `causes`, `work` | How to write each film | About 50,000 characters read before the first line |
| `start brief.md` | Size, words, times and colours in half a second. It says itself that a boat and a bus are missing | Which picture carries which line: mine to decide |
| First version, `look` on all three | Nothing: it stopped with `a number or a name is missing in a formula` | No file, no line. Found by checking the films one by one |
| `look` on each film | One warning for the product, one for the story, three for the launch, no errors | See the next table |
| `brief`, `motion`, `read`, `facts`, `hear`, `why`, `doubts`, `retell` | Exact times and sizes, the silent stretches, one good cure from `why` | Several answers were wrong, below. `retell` needs a fresh reader; I had none, so its question is unanswered |
| Second version, `look`, `check` | 0 errors, 0 warnings in all three | |
| `render` | 5 to 9 s for each film with two threads | I looked at still pictures and at numbers, not at the running video |

### What was wrong in the first versions, and who found it

| Film | Fault | Found by |
|---|---|---|
| Launch | The brief says "the clock turns to 00:13". I had not drawn a clock | My eye. `brief` said "The film does what the brief names." |
| Launch | The pin falls through the words "Call your own." | `check` |
| Launch | A hard cut into the close, almost empty for a moment | `check`, with a cure from `why` |
| Story | "So the village lit theirs", the turn of the story, showed as six tiny windows | My eye. No command said so |
| Story | "And the boat came home": the boat stopped in open water | My eye. `motion` gave "moves 477 px left", which is true |
| Story | "It went out" stood there for about 0.7 s while the lamp still burned | My eye, then the times in `motion` |
| Story | The last scene faded in over the old one, two titles on top of each other | `doubts` asked about it, the picture settled it |
| Story | First words too small | `check`, with a cure from `why` |
| Product | The pot looked sad while its plant was still healthy | My eye |
| Product | The price was 47 px beside a name of 175 px. `read` said "ok" | My eye |

What the numbers found were faults of **drawing**: crossing, size, emptiness. What they missed were faults of **meaning**: the picture did not do what the words said at that moment. This is a count of ten faults by the person who made them, so it shows a direction and no rate.

`look` also left out the most important moment of the second story film. Its pictures stand at 6.7 s and 9.2 s; the village lights up between them.

### Answers of the program that were wrong

Each was seen in these films. The ones marked * were repeated in a film of a few lines.

1. `brief` ends with "The film does what the brief names." when a thing of the brief does not exist in the film at all.* This goes further than [issue 147](https://github.com/xhusnain/postyframes/issues/147).
2. `brief` says "#leaves does not do this, it never moves". `motion` reports the same leaves moving up by 393 px. The group stands still, its children move.
3. `facts` gives contrast 1.0 for black letters on a white sign, when the film's ground is black.* The sheet repeats it: "words 1.0 contrast at the weakest".
4. `read` says the name "The Lamp" first comes at 0.0 s. It found "the lamp" inside a sentence of the story.
5. In a tall film, `<ending style="font-size: 150px">` gave a name of 155 px, and 200 px gave one of 70 px. Asking for more made it smaller by half.
6. A colour chosen by a formula gives a good message on its own, but inside `<repeat>` only `a number or a name is missing in a formula`, without a line.*
7. The guide writes a place for `enter` as `"50% 30%"` in quotes. With quotes it is refused, without them it works. `open #light` and `open #boat` were refused too, because parts of a drawing do not count as elements there.

## Part 2: what is known

Every source below was opened on 26 December 2026. "Read" says how much: **text** means the original paper, of which I read the abstract, the sample and the passages about the result, not every page. **Abstract** means only that. Nobody below studied short drawn films made from HTML, so each line is a lead for us and no rule.

### Where people look

| What | Kind | For whom it holds | Read |
|---|---|---|---|
| Movement and flicker told best where people looked. Moments when everybody looked at the same spot could be predicted from movement. The authors leave open whether movement pulls the eye or only goes with what matters in the scene. [Mital and others 2011](https://homepages.inf.ed.ac.uk/rhill2/pubs/Mital_(2011)_Clustering_of_gaze_during_dynamic_scene_viewing.pdf) | Measured, eye tracking | 42 people aged 18 to 36, many kinds of video, no task | Text |
| People with and without the story before it looked at nearly the same places in a film clip, but understood it differently. **So the right gaze does not prove that the film was understood.** [Loschky and others 2015](https://pmc.ncbi.nlm.nih.gov/articles/PMC4659561) | Measured | One 12 s clip of a James Bond film; 98 and 88 people in the first two of three experiments | Text |
| "The audience's eye must be led to exactly where it needs to be at the right moment", and "only one idea be seen by the audience at a time". [Lasseter 1987](https://www.ics.uci.edu/~fowlkes/class/ics162/exercises/lasseter.pdf) | Opinion of a practitioner | Character animation | Text |

### Cuts

| What | Kind | For whom it holds | Read |
|---|---|---|---|
| People told to press a button at each cut missed 32.4% of cuts inside a movement, 25.1% inside one scene and 9.4% between scenes. [Smith and Henderson 2008](https://bop.unibe.ch/JEMR/article/download/2264/3460/8488) | Measured | **Seven people**, seven feature films | Text |
| Movement after the cut hides it, movement before it did not matter. Without sound the effect mostly went away. [Smith and Martin-Portugues Santacreu 2016](https://ualresearchonline.arts.ac.uk/id/eprint/21152/2/4592cb6f-bad6-4ef9-a488-be3cb33fee43.pdf) | Measured | 32 people before exclusions, Hollywood clips | Text |
| Give up continuity of space first, then the place in the picture and where the eye is, then rhythm; keep story and emotion. [Walter Murch, interview](https://www.webofstories.com/play/56728) | Opinion of a film editor | Feature films. The percentages often quoted with this rule are not in the interview; I did not open his book | Transcript, through a page summary |

### Words and pictures

| What | Kind | For whom it holds | Read |
|---|---|---|---|
| When pictures showed what the voice said, people remembered more of the words and understood the story better. **They remembered less of the pictures.** [Drew and Grimes 1987](https://doi.org/10.1177/009365087014004005) | Measured | College students, television news with a speaker | Abstract; it gives no numbers |
| Matching sound and picture helps memory for what is heard more than for what is seen. Memory for pictures depends more on how much there is to take in. Over 75% of earlier results went the way this theory says. [Lang 1995](https://doi.org/10.1177/009365095022001004) | Review and theory | Television messages | Abstract |
| Words and the matching picture at the same time beat one after the other: 8 of 8 tests, median effect 1.31. Words beside their part of the picture: 9 of 9, 0.82. Leaving out what does not belong and pointing to what matters helped too. [Mayer, chapter](https://www.unh.edu/teaching-learning-resource-hub/sites/default/files/media/2023-06/itow-research-based-principles-for-designing-multimedia-instruction-mayer.pdf) | Measured, summed up by the author of most of the tests | Lessons, not advertising. "At the same time" is about **spoken** words. He says it holds more for long lessons than for short ones | Text |
| Charts that move into the next one mostly led to smaller errors than charts that jump. Breaking a change into steps was mostly liked better, and helped only in some cases. [Heer and Robertson 2007](http://vis.berkeley.edu/papers/animated_transitions/2007-AnimatedTransitions-InfoVis.pdf) | Measured | 24 people used to charts, changes of 1.25 s | Text |
| Most people followed subtitles of 20 characters a second and still saw the picture. Slow ones made them read twice. [Szarkowska and Gerber-Morón 2018](https://doi.org/10.1371/journal.pone.0199331) | Measured | 74 speakers of English, Polish and Spanish; dialogue in films, at a desk | Text |

### What stays, and the name

| What | Kind | For whom it holds | Read |
|---|---|---|---|
| Things on screen at the moment when one event ends and the next begins were recognised better five seconds later. [Swallow, Zacks and Abrams 2009](https://doi.org/10.1037/a0015631) | Measured | Clips from films, everyday actions | Abstract |
| How people judged a clip afterwards hung on moments of it and hardly on its length. [Fredrickson and Kahneman 1993](https://bear.warrington.ufl.edu/brenner/mar7588/Papers/fredr-kahneman-jpsp1993.pdf) | Measured, feelings and not memory | 32 and 96 people, clips without a plot | Text |
| The same rule of "peak and end" did worse than a plain average for a richer film, and had gone a week later. [Strijbosch and others 2019](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2019.01705/full) | Measured | 40 students, one film in virtual reality | Text, through a page summary |
| Subtitles that repeat the voice raised memory of the brand, for example 65% against 31%. When the voice never said the brand, subtitles lowered it: 55.6% against 87.5%. [Brasel and Gips 2014](https://betatest.planetread.org/pdf/SLS_in_advertising.pdf) | Measured | Students, television advertisements on a large screen | Text |
| A brand in the middle of the picture made people leave sooner, its size did not. A model says short repeated appearances lose fewer people than one long one. [Teixeira, Wedel and Pieters, draft of 2008](https://marketing.wharton.upenn.edu/wp-content/uploads/2016/10/reixwira_moment_to_moment_optimal_branding.pdf) | Measured; the part about short appearances is calculated | 1,998 television viewers, 31 advertisements shown back to back | Text of the draft, not of the printed paper |
| Saying the brand name plainly often gave more recall than a slogan or a mascot, and people did not like the advertisement less. [Study in the Australasian Marketing Journal, 2016](https://digital.library.adelaide.edu.au/server/api/core/bitstreams/3e52dbaa-5172-49ba-b9c9-fb068a38214f/content) | Measured | 1,224 women in one Australian city; **magazine pages, not film** | Text |
| Show the product or brand in the first five seconds, make the call to act visible and audible. [Google, ABCD guide](https://services.google.com/fh/files/misc/youtube_google_abcd_reference_guide_en.pdf) | Advice of a seller of advertising. It says itself: "correlational data, but does not guarantee future performance" | YouTube advertisements | Text |

### What this says about our three films

- The strongest line for an agent is that **words and picture should say the same thing at the same time**. It is also the fault I made most often in part 1. The evidence is about spoken words in news and lessons; our films show written words, where eye and picture compete. That gap is not closed.
- Advice against advice: show the brand early (Google), and a brand in the middle drives people away (Teixeira). Both can be true, early and small. Our films do not settle it.
- A film can lead every eye well and still not be understood. So no number about gaze can say that a film is clear.

### Looked for and not used

- Grimes 1990 and Schroeder and Cenkci 2018, both on words matching pictures: the publisher's pages did not open and no free abstract was found.
- Figures such as "75% of people watch without sound": found only on pages that sell captions.
- No study was found on short drawn films or on films made by agents.

## Part 4: two proposals

Three were allowed. I found two I would defend, and one that failed when I tried it.

### 1. "What does the picture do while this line is on?"

**The agent asks** for each line of words: does anything besides the words change when it comes, or while it stands?

**The answer**, in words and numbers, for the first launch film. The numbers are measured from the rendered film, the wording is a proposal:

```
0.0 s  "Last bus: 00:12."   9.5% of the picture changes. #bus leaves, 1.1 to 2.3 s
2.6 s  "It's 00:13."        0.0%. Nothing but the words changes in 2.2 s
```

The brief had asked for a clock there. The other lines I looked at:

| Film | Line | First version | Second version |
|---|---|---|---|
| Story | "So the village lit theirs." | 5.3% | 39.9% |
| Story | "And the boat came home." | 1.8% | not comparable, the next scene had begun inside the window |
| Product | "Thirsty? It glows." | 1.3% | 1.8% |

The last one is a weak place that I had not seen. The main promise of the product is a small lamp. It is still in the film.

**How it was measured:** a script outside the program. Frames at 10 a second, 96 px on the short side, all places where words ever stand left out. A pixel counts as changed when a colour differs by more than 24 of 255. The larger of two numbers counts: the change in the 0.6 s around the arrival, and the change while the line stands. Under 2% is "quiet"; I chose that limit before I ran it on other films.

**Tried on 22 films of this project that I did not make** (templates, styles, examples; three more gave no lines, two were not rendered): 7 of 161 lines were quiet, and **none of the seven looked like a fault from its text**: three were lines on closing cards, one a source line, three were part names in a 3D drawing. I did not open those films for this. In my own six versions 6 of 38 lines were quiet.

**What is weak:**
- It missed the village: 5.3% is over the limit, and the scene still did not work for me.
- It is wrong when the event is itself made of words. In the second launch film the clock turns to 00:13, and the script says 0.3%, because places with words are left out.
- It counts change, not meaning. A cloud passing behind "It's 00:13." would have hidden the missing clock.
- An older check of ours, "other things move while a line is read", [came out the wrong way](tried-and-dropped.md) on 110 films. This asks the opposite question, but it warns us not to expect much.

So it should be **an answer when asked, for example a column in `motion`, and never a warning**.

**A test that could prove it useless:**
1. Films by at least five makers who do not know of this question, 60 lines or more, closing cards and labels left out.
2. At least ten people see each film once with sound, then each line again, and answer: "Did the picture show what the words said?" yes or no.
3. Drop it if the share of "no" for quiet lines is not at least 30 points above the share for the other lines. Drop it too if fewer than ten lines are quiet, because then it seldom has anything to say.
4. The limit of 2% stays as it is during the test.

**Why it might matter to people:** pictures that match the words helped memory and understanding of the words in television news and in lessons (part 2). Whether that holds for written words in a film of ten seconds is not known. The test above would tell.

### 2. "Which things of my brief are not in the film, and what did you not check?"

**The agent asks** at the end, before it hands over. This belongs to [issue 147](https://github.com/xhusnain/postyframes/issues/147), which asks for a line for each movement that was not understood. New here: **say when the thing itself is missing.**

**The answer** today, for the first launch film: `5 of 5 words found. The film does what the brief names.` Proposed:

```
not in the film  "the clock turns to 00:13": nothing is called clock
not checked      "the bus drives away": #bus moves 1,100 px right, 1.1 to 2.3 s. Is that it?
ok               "the pin drops": #pin moves down, 4.7 to 5.7 s
not checked      "the bus drives in": #bus2 moves 592 px right, 7.5 to 8.3 s. Is that it?
1 thing of the brief is not in the film, 2 movements were not checked.
```

The missing clock repeated in a few lines: a brief with `Movement: the clock turns; the ball drops.` and a film with only a `#ball` that falls. `brief` answers that the film does what the brief names, and ends with 0.

**What is weak:** not built, not even as a script. It leans on names. A clock drawn without `id="clock"` would be called missing. It says nothing about whether a viewer would miss the clock.

**A test that could prove it useless:** 20 films with their briefs from other makers. Somebody who did not build the check lists by hand which things are missing. Drop the "not in the film" line if more than 1 in 10 of them is wrong, or if no film of the 20 has a missing thing. The "not checked" line needs no such test: it only stops the program from claiming what it did not look at.

### Tried and not proposed: "does the eye have to jump at a cut?"

Editors care about it, and people do look where things move. I took the middle of the last movement before each cut and of the first one after it, in all six versions. The numbers looked alike for cuts I found good and cuts I found bad. At several cuts the last movement was more than a second old, so the eye was probably reading words. Eight cuts are few, but nothing pointed the right way.

## Part 3: how the test with people should run

**Not done.** It needs ten real people who agreed. No AI may stand in for them, and no answer may be filled in later.

1. **Films:** six to eight, 8 to 20 seconds, by several makers. Include at least two that the makers think are weak. Fix the list before anybody watches.
2. **People:** ten or more who do not work on this project. Ask for consent in writing. Keep age group, language and phone or computer; no names. Say that they can stop at any time.
3. **Before the first film:** write down the exact questions and the rules for "keep" and "drop". Store a checksum of our own guesses.
4. **Watching:** alone, on the device they normally use, once, without a pause, with sound; note if the sound was off. Each person gets another order.
5. **Straight after each film**, in this order and in their own words: What happened? What was it for? What was it called? What do you remember seeing? Was there a moment that was confusing or dull?
6. **Then once more**, line by line, for proposal 1: "Did the picture show what the words said?" yes or no.
7. **At the end:** which film would you show to somebody, and why?
8. **Reading the answers:** two people sort them into right, partly right and wrong without knowing what our numbers said. Report how often the two agree. Publish the counts, also when they go against us, and the answers only with consent.
9. **What ten people can tell:** big differences and faults nobody thought of. They can not prove a small gain. Report counts such as "7 of 10", not percentages.
