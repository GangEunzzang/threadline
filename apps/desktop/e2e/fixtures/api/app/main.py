from fastapi import FastAPI

from app.customers.router import router as customers
from app.orders.router import router as orders

app = FastAPI(title="Orders API")
app.include_router(orders, prefix="/orders", tags=["orders"])
app.include_router(customers, prefix="/customers", tags=["customers"])


@app.get("/health")
def health() -> dict[str, str]:
    return {"status": "ok"}
