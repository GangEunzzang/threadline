import httpx


class Mailer:
    async def send(self, to: str, subject: str) -> None:
        async with httpx.AsyncClient() as client:
            await client.post("https://api.mail.example/v1/messages", json={"to": to, "subject": subject})
