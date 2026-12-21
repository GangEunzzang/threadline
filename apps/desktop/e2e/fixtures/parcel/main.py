from fastapi import FastAPI

from app.notification.router import router as notification_router
from app.orders.router import router as orders_router

app = FastAPI(title="Parcel API")
app.include_router(orders_router, prefix="/orders")
app.include_router(notification_router, prefix="/notification")
