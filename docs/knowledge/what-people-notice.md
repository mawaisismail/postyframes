# What people notice in a film, and how an agent can know it first

For [issue 160](https://github.com/xhusnain/postyframes/issues/160). State: 26 December 2026, PostyFrames 0.9.34.

**Done:** part 1, three films made and logged.
**Next:** part 2, what studies and practitioners say, each source opened. Part 4, at most three proposals with a test that can kill them.
**Open questions:** no person has watched these films. Part 3 (ten real people) is not done; how to run it will be written here.

## Part 1: three films, one maker

One agent (Claude Opus 5.6) made three films from [three briefs](what-people-notice/brief.md) with the program's own help: [a product](what-people-notice/product.html), [a story](what-people-notice/story.html), [a launch](what-people-notice/launch.html). The brands are invented. These are **notes from work, not a measurement**: one maker, three films, no viewer. The maker knew issues 146 to 149 beforehand and had read `docs/knowledge`, so this is not a test of a newcomer.

The story film uses a free piece of music that is not in this folder: `postyframes music get pond` beside the film.

### Step by step

| Step | Learned | Guessed, or wrong |
|---|---|---|
| `guide`, parts 1 to 3, `sound`, `causes`, `work` | How to write each film | About 58,000 characters read before the first line |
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
