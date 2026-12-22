from fastapi import APIRouter, HTTPException

from app.orders import service
from app.orders.schemas import OrderIn, OrderOut

router = APIRouter()


@router.get("")
def list_orders(status: str | None = None) -> list[dict]:
    return [o.__dict__ for o in service.find_orders(status)]


@router.get("/{order_id}")
def read_order(order_id: int) -> dict:
    order = service.get_order(order_id)
    if order is None:
        raise HTTPException(status_code=404, detail="No such order")
    return order.__dict__


@router.post("", status_code=201)
def create_order(payload: OrderIn) -> OrderOut:
    """Create an order for a customer."""
    return OrderOut(id=service.next_id(), **payload.model_dump())
