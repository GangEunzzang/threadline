from app.notification.outbox import Outbox


class NotificationService:
    def __init__(self) -> None:
        self.outbox = Outbox()

    def send(self, to: str, text: str) -> dict:
        return self.outbox.put({"to": to, "text": text})
