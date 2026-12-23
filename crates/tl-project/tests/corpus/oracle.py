"""Asks the frameworks themselves what the Python cases of the corpus serve, and compares it with `-- expect --`.

The expectations are written by hand; this catches the person who wrote them, with nothing of Threadline's involved:

    uv run --no-project --with-requirements crates/tl-project/tests/corpus/oracle-requirements.txt \\
        python crates/tl-project/tests/corpus/oracle.py [case…]

A case says how to load its application in a comment under `-- expect --`: `# served by: fastapi services/billing billing.main:app`.
With `--routes <kind> <folder> <module:app>` it prints the routes of any application instead, as a JSON list.
"""

import importlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def plain(path):
    path = re.sub(r"\(\?P<(\w+)>[^)]*\)", r"{\1}", path)
    path = re.sub(r"<(?:[^:<>]+:)?(\w+)>", r"{\1}", path)
    path = re.sub(r"\{(\w+):[^}]*\}", r"{\1}", path)
    return "/" + path.replace("^", "").replace("$", "").replace("\\Z", "").replace("\\", "").lstrip("/")


def starlette_routes(routes, prefix=""):
    from starlette.routing import Mount, WebSocketRoute

    try:
        # Newer FastAPI keeps an included router as one entry and works its routes out on request.
        from fastapi.routing import iter_route_contexts
        entries = [(c.original_route, c.path) for c in iter_route_contexts(routes)]
    except ImportError:
        entries = [(r, getattr(r, "path", "")) for r in routes]
    for r, path in entries:
        if getattr(getattr(r, "endpoint", None), "__module__", "") == "fastapi.applications":
            continue
        if isinstance(r, Mount):
            yield from starlette_routes(r.routes or [], prefix + path)
        elif isinstance(r, WebSocketRoute) or type(r).__name__ == "APIWebSocketRoute":
            yield "WS", prefix + path
        else:
            by_class = isinstance(r.endpoint, type)
            methods = {m for m in ("GET", "POST", "PUT", "PATCH", "DELETE") if hasattr(r.endpoint, m.lower())} if by_class else set(r.methods or ())
            # Starlette answers HEAD wherever it answers GET; FastAPI only where the code asks for it.
            if type(r).__name__ != "APIRoute":
                methods -= {"HEAD"}
            for m in methods:
                yield m, prefix + path


def flask_routes(app):
    for rule in app.url_map.iter_rules():
        if rule.endpoint == "static" or rule.rule.startswith("/swaggerui") or "swagger" in rule.endpoint or rule.endpoint in ("root", "specs", "doc"):
            continue
        for m in rule.methods - {"HEAD", "OPTIONS"}:
            yield m, rule.rule


def django_routes(module):
    import django
    from django.conf import settings
    from django.urls import URLResolver, get_resolver

    apps = [p.name for p in Path(".").iterdir() if (p / "models.py").exists()]
    settings.configure(ROOT_URLCONF=module, SECRET_KEY="x", INSTALLED_APPS=["django.contrib.admin", "django.contrib.auth", "django.contrib.contenttypes", "django.contrib.messages", "rest_framework", *apps])
    django.setup()

    def walk(patterns, prefix):
        for p in patterns:
            here = prefix + plain(str(p.pattern)).lstrip("/")
            if isinstance(p, URLResolver):
                if p.app_name != "admin":
                    yield from walk(p.url_patterns, here)
                continue
            if "{format}" in here or "api-root" == p.name:
                continue
            view = p.callback
            cls = getattr(view, "cls", None) or getattr(view, "view_class", None)
            methods = [m.upper() for m in getattr(view, "actions", None) or []] or [m.upper() for m in ("get", "post", "put", "patch", "delete") if cls and hasattr(cls, m)] or ["ANY"]
            for m in methods:
                if m != "HEAD":
                    yield m, "/" + here

    return walk(get_resolver().url_patterns, "")


def routes(kind, folder, target):
    sys.path.insert(0, str(Path(folder).resolve()))
    import os

    os.chdir(folder)
    if kind == "django":
        found = django_routes(target)
    else:
        module, name = target.split(":")
        app = getattr(importlib.import_module(module), name.removesuffix("()"))
        app = app() if name.endswith("()") else app
        found = flask_routes(app) if kind == "flask" else starlette_routes(app.routes)
    return sorted({f"{m} {plain(p)}" for m, p in found})


def unpacked(text, into):
    files, at = {}, None
    for line in text.splitlines(keepends=True):
        head = re.fullmatch(r"-- (.+) --\n?", line)
        if head:
            at = head[1]
            files[at] = ""
        elif at:
            files[at] += line
    expect = files.pop("expect")
    for path, body in files.items():
        (into / path).parent.mkdir(parents=True, exist_ok=True)
        (into / path).write_text(body, encoding="utf-8")
    return expect


def main(only):
    failed = asked = 0
    for case in sorted(Path(__file__).parent.glob("*.txtar")):
        text = case.read_text(encoding="utf-8")
        served = re.findall(r"^# served by: (\w+) (\S+) (\S+)$", text, re.M)
        if not served or only and not any(o in case.stem for o in only):
            continue
        with tempfile.TemporaryDirectory() as tmp:
            expect = unpacked(text, Path(tmp))
            said = set()
            for kind, folder, target in served:
                out = subprocess.run([sys.executable, __file__, "--routes", kind, str(Path(tmp) / folder), target], capture_output=True, text=True)
                if out.returncode:
                    sys.exit(f"{case.stem}: {target} doesn't load\n{out.stderr[-2000:]}")
                said |= set(json.loads(out.stdout))
            want = {plain_line(l) for l in expect.splitlines() if re.match(r"[A-Z]+ /", l)}
            asked += len(said)
            for l in sorted(said - want):
                print(f"{case.stem}: served and not expected: {l}")
            for l in sorted(want - said):
                print(f"{case.stem}: expected and not served: {l}")
            failed += len(said ^ want)
    print(f"{asked} routes asked, {failed} differ")
    return 1 if failed or not asked else 0


def plain_line(line):
    method, path = line.split(" | ")[0].strip().split(" ", 1)
    return f"{method} {plain(path)}"


if __name__ == "__main__":
    if sys.argv[1:2] == ["--routes"]:
        print(json.dumps(routes(*sys.argv[2:5])))
    else:
        sys.exit(main(sys.argv[1:]))
