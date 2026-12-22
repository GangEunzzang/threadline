from fastapi import APIRouter

from app.auth.dependencies import CurrentStaff

router = APIRouter(prefix="/staff/notifications", tags=["staff-notifications"])


@router.get("")
async def list_notifications(staff: CurrentStaff) -> list[dict]:
    return []


@router.post("/{notification_id}/retry")
async def retry_notification(notification_id: int, staff: CurrentStaff) -> dict[str, bool]:
    return {"ok": True}
