from app.orders.service import OrderService


def test_create_then_get() -> None:
    service = OrderService()
    order = service.create_order({"item": "box"})
    assert service.get_order(order["id"])["item"] == "box"
