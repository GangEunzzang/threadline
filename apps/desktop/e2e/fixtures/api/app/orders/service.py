from decimal import Decimal

from app.orders.models import Order

ORDERS = [
    Order(id=1, customer_id=7, total=Decimal("42.50"), status="paid"),
    Order(id=2, customer_id=7, total=Decimal("9.99"), status="open"),
    Order(id=3, customer_id=9, total=Decimal("120.00"), status="paid"),
]


def find_orders(status: str | None = None) -> list[Order]:
    return [o for o in ORDERS if status is None or o.status == status]


def get_order(order_id: int) -> Order | None:
    return next((o for o in ORDERS if o.id == order_id), None)


def next_id() -> int:
    return max(o.id for o in ORDERS) + 1
