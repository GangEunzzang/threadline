# Conventions

Requests go router → service → repository. A lower layer never imports a higher one.

- `find_*` returns `None` when nothing matches.
- `get_*` raises when nothing matches.
- Keep every `__init__.py` empty.

See `app/orders/repository.py` for the shape to copy.
