from fastapi import APIRouter

from app.orders.service import OrderService

router = APIRouter()


@router.get("/{order_id}")
async def get_order(order_id: int) -> dict:
    return OrderService().get_order(order_id)


@router.post("")
async def create_order(payload: dict) -> dict:
    return OrderService().create_order(payload)
