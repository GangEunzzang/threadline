"""Compiles every module without importing it, so the checks need nothing installed."""
import pathlib
import sys

failed = 0
for path in sorted(pathlib.Path(".").rglob("*.py")):
    if any(part.startswith(".") for part in path.parts):
        continue
    try:
        compile(path.read_text(encoding="utf-8"), str(path), "exec")
    except SyntaxError as error:
        failed += 1
        print(f"{path}: {error}")
print(f"{failed} files failed" if failed else "all files compile")
sys.exit(1 if failed and "--strict" in sys.argv else 0)
