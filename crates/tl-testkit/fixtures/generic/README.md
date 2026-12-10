# Generic driver fixtures

`../opencode/*.jsonl` are recorded from a real `opencode run --format json` (1.19.6, free model, no sign-in) with paths rewritten to `/work/probe`.

The files here are built from each CLI's documented output schema (field names from its docs or source), because these CLIs need a paid sign-in to record a run:
Gemini CLI `--output-format stream-json`, Qwen Code `--output-format stream-json`, Amp `--stream-json`, Cursor Agent `--output-format stream-json`,
Goose `--output-format stream-json`, Copilot CLI `--output-format json`. Aider and Crush print plain text.
