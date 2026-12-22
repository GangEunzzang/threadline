from fastapi import APIRouter

from app.auth.scheme import LoginRequest, TokenResponse

router = APIRouter(prefix="/auth", tags=["auth"])


@router.post("/login", response_model=TokenResponse)
async def login(body: LoginRequest) -> TokenResponse:
    """Trades an email and password for a token."""
    return TokenResponse(token="t")


@router.post("/refresh", response_model=TokenResponse)
async def refresh(body: LoginRequest) -> TokenResponse:
    return TokenResponse(token="t")
