# Agent notes

- Routes call services; services own the rules. Keep SQL out of routers.
- Every new route gets a test in `tests/`.
- Run `uv run pytest -q` before you finish.
