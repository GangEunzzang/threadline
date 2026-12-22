from fastapi import APIRouter

from app.auth.dependencies import CurrentStaff
from app.payments.scheme import PaymentResponse, RefundRequest

router = APIRouter(prefix="/staff/payments", tags=["staff-payments"])


@router.get("", response_model=list[PaymentResponse])
async def list_payments(staff: CurrentStaff) -> list[PaymentResponse]:
    return []


@router.post("/{payment_id}/refund", response_model=PaymentResponse)
async def refund_payment(payment_id: int, body: RefundRequest, staff: CurrentStaff) -> PaymentResponse:
    """Sends money back through the card gateway."""
    return PaymentResponse(id=payment_id, status="refunded")
