# Architecture

Requests come in through the routers in `api/`, which only check who is calling and hand over to a service in `app/`. Services own the rules; entities map the tables. Slow work runs in Celery tasks under `worker/tasks/`.

| Layer | Folder |
|---|---|
| Routers | `api/<domain>/` |
| Services, entities, schemes | `app/<domain>/` |
| Tasks | `worker/tasks/` |
