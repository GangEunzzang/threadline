from typing import Annotated

from fastapi import Depends, HTTPException, Query
from fastapi.security import APIKeyHeader
from sqlalchemy.ext.asyncio import AsyncSession

api_key_header = APIKeyHeader(name="X-Depot-Key")


class Admin:
    id: int
    name: str


async def get_db() -> AsyncSession:
    yield None


async def get_current_admin() -> Admin:
    raise HTTPException(status_code=401)


async def require_admin(admin: Admin = Depends(get_current_admin)) -> None:
    return None


CurrentAdmin = Annotated[
    Admin,
    Depends(get_current_admin),
]
DbSession = Annotated[AsyncSession, Depends(get_db)]
PageSize = Annotated[int, Query(ge=1, le=100, description="Rows per page")]
