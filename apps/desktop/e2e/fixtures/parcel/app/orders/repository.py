class OrderNotFound(Exception):
    pass


class OrderRepository:
    def __init__(self) -> None:
        self.rows: dict[int, dict] = {}

    def find_by_id(self, order_id: int) -> dict | None:
        return self.rows.get(order_id)

    def get_by_id(self, order_id: int) -> dict:
        row = self.find_by_id(order_id)
        if row is None:
            raise OrderNotFound(order_id)
        return row

    def save(self, payload: dict) -> dict:
        row = {"id": len(self.rows) + 1, **payload}
        self.rows[row["id"]] = row
        return row
