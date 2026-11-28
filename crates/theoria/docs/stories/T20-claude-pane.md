# T20 — A Claude Code pane in the gallery

*Pulled by: nothing yet. Proposed 2026-11-28 and written up so the design is
on hand; it waits in the backlog until a consumer's work shows the need. The
need would look like this: a session in slp or pyle where switching between
the gallery and a separate Claude Code session costs more than this story
would take to build.*

## Story

As a Leptos developer working in the gallery, I want to ask Claude Code to
change the component I am looking at from a pane beside the stage, and see
the result in the stage when Trunk rebuilds, so that I can iterate on a
component without leaving the gallery and without telling Claude which story,
which args, and which file I mean.

## Vertical slices

- **T20.0 — a chat pane backed by headless Claude Code**
  - [ ] `theoria serve --claude` starts the user's `claude` CLI as a child
        process, with the stories crate's directory as its working
        directory, in `--print` mode with `--input-format stream-json` and
        `--output-format stream-json`, and stops it when `serve` exits
  - [ ] without `claude` on `PATH`, `serve --claude` fails at start and
        names the missing binary; `serve` without `--claude` never looks for
        it
  - [ ] the gallery shows the pane only when `serve` was started with
        `--claude`, and `theoria build` never emits it
  - [ ] a message typed in the pane reaches Claude, and the reply streams
        into the pane, with each tool call (its name and target file)
        shown as it runs
  - [ ] the bridge between the pane and the child listens on `127.0.0.1`
        only, and refuses a connection without the token that `serve`
        prints in the gallery's URL, or whose `Origin` is not the gallery's
  - [ ] edits are pre-approved (`--permission-mode acceptEdits`) and
        nothing else is: `--permission-prompts none` denies anything that
        would prompt, and the pane shows each denial
  - [ ] the conversation outlives Trunk's reload: the session belongs to
        the `serve` process, and a reloaded pane reconnects and shows the
        transcript so far
- **T20.1 — the selected story as context**
  - [ ] each message carries the selected story's full name, its current
        args, and the path of the file that defines it, so "make the border
        thinner" needs no other explanation
  - [ ] the pane shows what it attached, and the user can drop it from a
        message
- **T20.2 — permission prompts answered in the pane**
  - [ ] `serve` passes `--permission-prompts host` with a
        `--permission-prompt-tool` that theoria-cli serves as an MCP tool
        (through `--mcp-config`); a prompt shows in the pane with what
        Claude wants to run, and Allow or Deny answers it
  - [ ] a prompt still open when the pane reloads shows again after the
        reload
  - [ ] a prompt nobody answers within a bound is denied, and the pane
        says so
- **T20.3 — stop a turn**
  - [ ] a Stop button interrupts the turn in progress, and the session
        stays open for the next message

## Notes / refs

- Why the CLI and not the Agent SDK: the SDK is TypeScript or Python, and
  theoria-cli is Rust. Starting the user's own `claude` keeps the CLI pure
  Rust, and it uses the user's own install and login, so theoria never
  handles a credential. Moving to the SDK later would mean reading
  Anthropic's terms on which login a third-party tool may offer.
- The flags above were checked against `claude --help` from Claude Code
  2.1.261 on 2026-11-28, not by running a session. `--input-format
  stream-json` and `--include-partial-messages` work only with `--print`.
  `--permission-prompts` takes `host` (the SDK host or
  `--permission-prompt-tool` answers) or `none` (anything that would prompt
  is denied, and the permission mode decides the rest). The help says the
  SDK host can answer prompts itself over the stream, which would make
  T20.2 need no MCP tool, but that protocol is the SDK's and is not
  documented for other hosts; T20.2 uses the documented tool until it is.
- Security is the reason for the localhost bind, the token, and the
  `Origin` check in T20.0, not an extra. The bridge drives an agent that
  edits files and can run commands, and any page open in the same browser
  can try to reach a localhost WebSocket. (DNS rebinding gets past a
  localhost bind alone, which is what the `Origin` check is for.)
- Testable without an account: the bridge's decisions (accept or refuse a
  connection, frame a message, attach the story context) are plain
  functions a native test calls. The pane is a component tested under
  leptotes. theoria-e2e starts `serve --claude` with a fake `claude` on
  `PATH`, a script that answers stream-json with canned replies and tool
  calls, so CI needs neither a login nor the network.
- Rejected for the real thing, kept for a prototype: running the `claude`
  terminal app in the pane through xterm.js over a pseudo-terminal. It
  gives the full interface, prompts included, with no protocol work, but it
  brings JavaScript into a gallery that is pure Leptos and wasm, and it
  cannot attach the selected story. An afternoon with it would show
  whether the loop is worth T20.0.
- Not pulled: picking a model, resuming an earlier session, more than one
  session at a time, or Claude in a gallery built with `theoria build`.
