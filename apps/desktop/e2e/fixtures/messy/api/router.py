from fastapi import APIRouter, Depends

from api.pick_lists import admin as pick_lists_admin
from api.scanners import admin as scanners_admin
from api.shipments import admin as shipments_admin
from api.shipments import external as shipments_external
from app.auth.dependencies import require_admin

api_router = APIRouter()

admin_router = APIRouter(
    prefix="/admin",
    dependencies=[Depends(require_admin)],
)
admin_router.include_router(shipments_admin.router)
admin_router.include_router(scanners_admin.router)
admin_router.include_router(
    pick_lists_admin.router,
    prefix="/pick-lists",
)

api_router.include_router(admin_router)
api_router.include_router(shipments_external.router, prefix="/external")
