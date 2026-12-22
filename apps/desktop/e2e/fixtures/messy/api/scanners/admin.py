from fastapi import APIRouter, UploadFile

from app.auth.dependencies import CurrentAdmin, DbSession
from app.scanners.schemas import Reading

router = APIRouter(
    prefix="/scanners/{scanner_id}/readings",
    tags=["scanners"],
)


@router.get("")
async def list_readings(scanner_id: str, admin: CurrentAdmin, db: DbSession, since: str | None = None) -> list[Reading]:
    """Readings a DOCK-9X scanner sent."""
    return []


@router.get("/{reading_id}")
async def read_reading(scanner_id: str, reading_id: int, admin: CurrentAdmin) -> Reading:
    return None


@router.post("/import")
async def import_readings(scanner_id: str, file: UploadFile, admin: CurrentAdmin) -> dict:
    """Load a scanner's offline log."""
    return {}
