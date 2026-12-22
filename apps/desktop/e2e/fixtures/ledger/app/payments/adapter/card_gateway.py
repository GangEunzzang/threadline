import httpx

from core.config import settings


class CardGateway:
    async def refund(self, payment_id: int, amount_cents: int) -> None:
        async with httpx.AsyncClient(base_url="https://gateway.cards.example/v2") as client:
            await client.post(f"/payments/{payment_id}/refunds", json={"amount": amount_cents})
