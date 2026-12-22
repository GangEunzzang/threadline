from typing import Annotated

from fastapi import APIRouter, BackgroundTasks, Cookie, Depends, Header, Query, Request, Response

from app.auth.dependencies import CurrentAdmin, DbSession, PageSize
from app.shipments.schemas import Shipment, ShipmentFilter, ShipmentIn, ShipmentState
from app.shipments.service import ShipmentService, get_shipment_service

router = APIRouter(
    prefix="/shipments",
    tags=["shipments"],
)


@router.get("", response_model=list[Shipment])
async def list_shipments(
    admin: CurrentAdmin,
    db: DbSession,
    filters: Annotated[ShipmentFilter, Depends()],
    page_size: PageSize = 20,
    page: int = Query(1, ge=1, description="Page number, from 1"),
) -> list[Shipment]:
    """List shipments, newest first."""
    return []


@router.post("", status_code=201)
async def create_shipment(
    payload: ShipmentIn,
    admin: CurrentAdmin,
    request: Request,
    tasks: BackgroundTasks,
    service: ShipmentService = Depends(get_shipment_service),
    idempotency_key: Annotated[str | None, Header()] = None,
) -> Shipment:
    """Book a shipment."""
    return service.create(payload)


@router.get("/{shipment_id}", response_model=Shipment)
async def read_shipment(shipment_id: int, admin: CurrentAdmin, db: DbSession, response: Response):
    return None


@router.patch("/{shipment_id}/state")
async def move_shipment(
    shipment_id: int,
    state: ShipmentState,
    admin: CurrentAdmin,
    session_id: Annotated[str | None, Cookie()] = None,
    dry_run: bool = False,
) -> Shipment:
    """Move a shipment to its next state."""
    return None


@router.delete("/{shipment_id}", status_code=204)
async def cancel_shipment(shipment_id: int, admin: CurrentAdmin, reason: str) -> None:
    return None
