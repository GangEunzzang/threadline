# Depot API

The backend of a warehouse desk: shipments, pick lists and the DOCK-9X hand scanners. There is no UI in this repository.

- [Conventions](docs/conventions.md)
- [Error codes](docs/conventions.md#1-error-code-규칙)
- [日本語ガイド](docs/ja/guide.md#インストール方法)

## Run it

```sh
python3 scripts/check.py --strict && python3 -m compileall -q api app main.py
```
