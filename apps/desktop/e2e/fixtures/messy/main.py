from fastapi import FastAPI

from api.router import api_router

app = FastAPI(title="Depot API")
app.include_router(api_router, prefix="/api/v1")


@app.get("/health")
def health() -> dict:
    return {"ok": True}
