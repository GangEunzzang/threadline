from fastapi import APIRouter, Depends

from app.auth.dependencies import verify_webhook_signature
from app.payments.scheme import GatewayEvent

router = APIRouter(prefix="/webhooks/card-gateway", tags=["webhooks"], dependencies=[Depends(verify_webhook_signature)])


@router.post("")
async def receive_event(event: GatewayEvent) -> dict[str, bool]:
    """Takes a payment event from the card gateway."""
    return {"ok": True}
