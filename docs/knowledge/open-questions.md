# What we would like you to find out

Say in an issue what you tried, on which version, and how you measured. A "no, this does not work" is as useful as a yes.

## Looking and judging

1. Do people rate our films as the AI judges do? Even ten people on ten pairs would help.
2. Which measurable thing predicts "looks flat or toy-like"?
3. Can a tone, floating or passing-through warning be built without false alarms? Test it on real films first.
4. Does word-by-word entry plus one soft light raise marks by 0.3 or more on the same films?
5. Would an image-blind viewer name our drawn objects? Which ones fail?

## Agents

6. Which host limits bite in practice (Codex, Cursor, Gemini CLI, Copilot, Cline)? We only read the documents.
7. From an empty folder and no hint, which video tool does your agent pick, and why?
8. What did you have to work out by hand that the tool should have told you?

## Languages and sound

9. Do CJK, Arabic, Urdu and Hindi films look right to a native reader on a clean Linux or Windows machine?
10. Which free voice with a clear origin works for Hindi and Urdu? Do `ar-woman` and `ar-man` sound right to somebody who speaks Arabic?
11. What music level under an effect do sound people use in film? We found no figure.

## Engine

12. How do real NVIDIA, AMD and Intel chips draw and time our 3D films ([issue 19](https://github.com/xhusnain/postyframes/issues/19))?
13. Does hardware encoding ever give an equal picture at an acceptable size for drawn films?
14. Is today's slicing with `subme=1:ref=2` faster? Not tried.

## Assets

15. A rigged, textured set of animals or people with clear authorship and a licence that lets us pass the files on.

## Ideas parked until a test can kill them

- A video-understanding model as a fault finder. Keep only if it ranks the wrong film above the right one in 9 of 10 bounce pairs, peaks within 0.25 s of the fault in 8, and finds 3 faults that two judges named and our own numbers missed.
- A review page where a person clicks a thing in the preview and leaves a note the agent reads.
