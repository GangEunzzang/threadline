from app.orders.repository import OrderRepository


class OrderService:
    def __init__(self) -> None:
        self.orders = OrderRepository()

    def get_order(self, order_id: int) -> dict:
        return self.orders.get_by_id(order_id)

    def create_order(self, payload: dict) -> dict:
        return self.orders.save(payload)
