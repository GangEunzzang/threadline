from fastapi import APIRouter

from app.auth.dependencies import CurrentStaff

router = APIRouter(prefix="/staff/reports", tags=["staff-reports"])


@router.get("/revenue")
async def revenue(staff: CurrentStaff, month: str) -> dict[str, int]:
    """Revenue of one month, from paid invoices."""
    return {"cents": 0}


@router.get("/overdue")
async def overdue(staff: CurrentStaff) -> list[dict]:
    return []
