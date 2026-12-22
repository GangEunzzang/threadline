from fastapi import APIRouter

from app.auth.dependencies import CurrentCustomer

router = APIRouter(prefix="/customer/payment-methods", tags=["customer-payment-methods"])


@router.get("")
async def list_payment_methods(customer: CurrentCustomer) -> list[dict]:
    return []


@router.put("/{method_id}/default")
async def make_default(method_id: int, customer: CurrentCustomer) -> dict[str, bool]:
    return {"ok": True}
