# Recorded agent transcripts

What the real agent CLIs printed, handed to hooks and saved, kept as fixtures so the parsers are tested against the real thing and not against lines someone typed from memory.

```
<agent>/<cli version>/<scenario>/
  stream.jsonl    what the driver reads from the CLI's standard output (`claude -p --output-format stream-json`, `codex exec --json`)
  hooks.jsonl     what the CLI handed each hook, one call a line, in order
  session.jsonl   the session file the CLI saved (`~/.claude/projects/…`, `~/.codex/sessions/…`)
  meta.json       agent, version, scenario, command, prompt, date, and `expect`
```

`expect` is what a person knows the session did (the tools it called, the files it wrote, what was refused, the states its hooks went through). It is written by hand after reading the recording, never copied from a parser's output. A target or prompt in `expect` may be the start of a long one.

## Who reads them

| Test | What it holds |
|---|---|
| `cargo test -p tl-agents --test recorded` | The Claude Code and Codex drivers read every `stream.jsonl` into one session, the expected tools, refusals and ending; every line kind is one somebody has looked at. The session readers (transcript, saved session, search index) read every `session.jsonl` into the prompts, tools and files in `expect`. |
| `cargo test -p tl-cli recorded_hook_calls` | Every call in `hooks.jsonl` becomes a request the service reads; the terminal status goes through `expect.hooks.states`; a session outside Threadline is collected under the CLI's own session id with the files it wrote. |
| `cargo test -p tl-daemon every_event_threadline_hooks` | Every hook event Threadline installs is one a recording really holds, or is named in `UNRECORDED`. |
| `node scripts/scrub-transcripts.mjs --check` | No fixture holds a home folder, an email address, a token, a real id or a name that must not be published, and each is in its scrubbed form. |

## Recording

Record again when a CLI's version changes, and when a bug came from output no fixture has. Old versions stay: they are how a parser keeps reading what an older CLI wrote.

```sh
node scripts/record-transcript.mjs --list
node scripts/record-transcript.mjs claude_code all
node scripts/record-transcript.mjs codex all
node scripts/record-transcript.mjs claude_code --scenario rename --prompt "Rename notes.txt to todo.txt." --allow Bash
```

Each scenario is one short session of your own signed-in CLI, so it costs a few cents. It runs in a throwaway git folder with a copied home that holds your sign-in and nothing else, so none of your sessions, settings, skills or projects is read. Never copy a session from your real `~/.claude/projects` or `~/.codex/sessions` into this folder.

Then:

1. Read every new file. The scrubber is a net, not a licence.
2. Fill in `expect` in `meta.json` from what you read.
3. `node scripts/scrub-transcripts.mjs --check`, then the tests above. A new line kind fails the driver test by name: decide whether the driver should read it, then add it to the list in `crates/tl-agents/tests/recorded.rs`.

## What the scrubber does

Paths become `/work/repo`, `/home/dev` and `/tmp`; the user and machine name become `dev` and `host`; email addresses become `dev@example.invalid`; remotes become `https://github.com/acme/repo`; tokens become `<token>`. Session, message, request and account ids become numbered placeholders (`00000000-0000-4000-8000-000000000001`, `msg_0001`), the same id getting the same placeholder in all three files, so calls and results still pair up. Signatures and encrypted reasoning become `<scrubbed>`. The vendor's own prompt text, the lists of tools, skills and commands installed on the recording machine, and strings over 2,000 characters are cut to `<trimmed>`; lines of a Claude Code session file that aren't conversation keep their kind and short fields only. Scrubbing a scrubbed file changes nothing.

Two things in the recordings are the recorder's, not a driver's: `--dangerously-bypass-hook-trust` in Codex's command (Codex runs a hook only once it is trusted, and the throwaway home has only the recorder's; Threadline itself never passes it and has Codex record trust for its own hooks instead, see `crates/tl-daemon/src/codex_trust.rs`), and hook events Threadline doesn't install (`SessionStart`, `PreToolUse`), recorded so a change in what the CLIs send is seen.
