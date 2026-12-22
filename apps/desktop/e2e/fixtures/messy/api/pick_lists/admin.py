from fastapi import APIRouter

from app.auth.dependencies import CurrentAdmin, DbSession
from app.pick_lists.schemas import PickList, PickListIn

router = APIRouter(tags=["pick lists"])


@router.get("")
async def list_pick_lists(admin: CurrentAdmin, db: DbSession, zone: str | None = None) -> list[PickList]:
    return []


@router.post("")
async def create_pick_list(payload: PickListIn, admin: CurrentAdmin) -> PickList:
    return None


@router.put("/{pick_list_id}")
async def replace_pick_list(pick_list_id: int, payload: PickListIn, admin: CurrentAdmin) -> PickList:
    return None
