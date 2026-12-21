from fastapi import APIRouter

from app.notification.service import NotificationService

router = APIRouter()


@router.post("/send")
async def send(payload: dict) -> dict:
    return NotificationService().send(payload["to"], payload["text"])
