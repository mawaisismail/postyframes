# npm and agents

## Finding the tool

- We found no vendor document saying how Claude Code, Codex, Cursor, Gemini CLI or Copilot choose a package. A study of Claude Code (2,430 prompts, early 2026) finds the repository's stack matters most and suggests training data plays a part ([Amplifying](https://amplifying.ai/research/claude-code-picks/report)). It covered no video tools. Our inference: a new package is not picked unprompted for a long time.
- npm search reads title, description, README and keywords; a new package may take two weeks to appear ([npm docs](https://docs.npmjs.com/searching-for-and-choosing-packages-to-download)).
- Nothing documents that agents look for `llms.txt` or `AGENTS.md` inside a package. Codex reads AGENTS.md from the project root to the working folder ([docs](https://learn.chatgpt.com/docs/agent-configuration/agents-md)); Claude Code loads a subfolder's file when it reads a file there ([docs](https://code.claude.com/docs/en/memory)). We do not ship self-loading instructions.
- A README should show a whole short film before the first command.

## Limits of agent hosts (documentation, read 23 December 2026; not tried)

| Host | What bites |
|---|---|
| Copilot CLI | MCP call stops at 30 s by default; answers over 20 KiB are handled apart |
| Codex | MCP call limit about 60 s |
| Claude Code | shell answers over about 30,000 characters go to a file; a failed command keeps about 10,000; MCP tool descriptions cut at 4,096 |

So: answer within 30 s or send progress and give a job to ask about later; put errors first; keep each guide part under 18,000 bytes.

## Lessons from watching agents use it

- Keep what an agent sees first (skill, help, tool list, error texts) short and right.
- Error messages that say the cause and the next command get followed.
- Unknown attributes accepted in silence make an agent believe a wrong film is right.
- Agents run `check` many times; put the brief's demands there, not in a command they rarely run.
- Agents redraw what exists unless the first draft already uses it.

## npm package

- Starter package plus one package per system as optional dependencies; no install script.
- Trusted publishing is set per package, so a brand-new package probably needs a first publish by a person with 2FA (not tested). Provenance needs trusted publishing, a public repository and a public package ([docs](https://docs.npmjs.com/trusted-publishers)). New packages can be staged and approved with 2FA ([docs](https://docs.npmjs.com/staged-publishing)).
- Security scanners may mark binary packages as native code ([Socket](https://socket.dev/glossary/native-code)); publish checksums and licences.

## MCP registry

- `server.json` needs a `packages` entry: `registryType: "npm"`, `identifier`, `version`, `transport: {"type": "stdio"}`, `runtimeHint: "npx"`, `packageArguments` with `mcp` ([package types](https://github.com/modelcontextprotocol/registry/blob/main/docs/modelcontextprotocol-io/package-types.mdx)).
- `package.json` needs `mcpName` equal to the server name; it is checked in the published package.
- A published registry version cannot be changed; the description is at most 100 characters.
- The registry is in preview and meant for marketplaces; being listed does not by itself add an install button to any client ([about](https://github.com/modelcontextprotocol/registry/blob/main/docs/modelcontextprotocol-io/about.mdx)).

## Not proven

No other company's agent was run against these limits. No agent has been measured picking the tool from a cold start.
