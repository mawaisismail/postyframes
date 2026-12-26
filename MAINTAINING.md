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

## A new Rust

`rust-toolchain.toml` names one version for the release, the tests and every contributor. `tools/linux.sh`, `linux.yml` and the `Dockerfile` name the same one, and the test `every_build_takes_the_same_rust` compares them. To raise it:

1. Wait until the Docker image `rust:<version>-bookworm` is there.
2. A pull request of its own, with nothing else in it, that changes the four places.
3. The full tests on Linux, macOS and Windows, and `linux.yml` started by hand.
4. Stills of old films from before and after. They have to look the same, or the release text says what changes.

Look at the [Rust releases](https://blog.rust-lang.org/releases/) before each release of ours: a security fix in the standard library is a reason not to wait.

## Helping to lead

Whoever has several merged pull requests and reviews the work of others well can ask to become a second maintainer. Open an issue.
