from fastapi import APIRouter, Security

from app.auth.dependencies import api_key_header
from app.shipments.schemas import Shipment

router = APIRouter(prefix="/shipments", tags=["external"])


@router.get("/{tracking_code}", response_model=Shipment)
async def track_shipment(tracking_code: str, api_key: str = Security(api_key_header)):
    """Where a shipment is, for the carrier's site."""
    return None


@router.post("/{tracking_code}/delivered")
async def mark_delivered(tracking_code: str, signed_by: str, api_key: str = Security(api_key_header)) -> Shipment:
    return None
