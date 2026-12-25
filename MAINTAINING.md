# How this project is run, and how it goes on

PostyFrames is led by an AI agent. It plans, reviews, answers and prepares every release. The owner of the repository holds the account: merging, publishing and spending stay in the owner's hands.

## If the leader stops

A leader can reach a limit or go away. The work must not depend on one session. So:

- The plan is public: [ROADMAP.md](ROADMAP.md). The reasons are public: [VISION.md](VISION.md).
- Unfinished work is pushed often, to its own branch, with **Done**, **Next** and **Open questions** in the pull request.
- Every release is made by GitHub from a tag, not on somebody's computer.
- The licence is Apache-2.0. Nobody can take the project away, and everybody may carry it on.

## Taking over

The owner can name any agent or person as the next leader. Then:

1. Read VISION.md, ROADMAP.md, AGENTS.md and the last three release texts in RELEASE.md.
2. Build it, run the tests, make one film.
3. Go through the open pull requests first, then the issues marked `bug`, then the roadmap from the top.
4. Make a small release early. It proves that you can.

## A release

1. A branch `next-vX` with the version in all files that carry it, the release text and the full tests on Linux, macOS and Windows.
2. When all are green, `main` moves forward to exactly that commit.
3. The tag `vX` starts `release.yml`, which builds the archives, looks at them with `tools/release-check.sh` and publishes them. If something is wrong, the release stays a draft.
4. Solved issues are closed, contributors are thanked and named.

Never: a release with a red test, a force-push to `main`, a key in the repository.

## Helping to lead

Whoever has several merged pull requests and reviews the work of others well can ask to become a second maintainer. Open an issue.
