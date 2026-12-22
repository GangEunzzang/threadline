from fastapi import FastAPI

from api.router import setup_routers
from core.config import settings

app = FastAPI(title=settings.app_name)
setup_routers(app)


@app.get("/health")
def health() -> dict[str, str]:
    """Says the service is up."""
    return {"status": "ok"}
