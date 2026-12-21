class Outbox:
    def __init__(self) -> None:
        self.rows: list[dict] = []

    def put(self, message: dict) -> dict:
        row = {"id": len(self.rows) + 1, "state": "waiting", **message}
        self.rows.append(row)
        return row
