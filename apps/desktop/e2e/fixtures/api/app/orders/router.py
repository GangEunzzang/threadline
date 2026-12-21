from fastapi import APIRouter, HTTPException

from app.orders import service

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
