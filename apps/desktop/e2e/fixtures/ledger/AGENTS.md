# Working in Ledger

- Routers in `api/` only check who is calling and hand over to a service in `app/`.
- A service never imports another domain's entity; ask that domain's service.
- Name read methods `find_*` when nothing may come back and `get_*` when it must.
- Every new endpoint gets a test under `tests/api/<domain>/`.
