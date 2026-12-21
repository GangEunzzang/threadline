# Orders API

A small FastAPI service for a shop's orders and customers. It stands in for a backend repository in Threadline's journeys.

## Run it

```sh
uv sync
uv run uvicorn app.main:app --reload
```

## Layout

- `app/orders`: routes, service and models for orders
- `app/customers`: customer lookup
- `tests`: pytest
