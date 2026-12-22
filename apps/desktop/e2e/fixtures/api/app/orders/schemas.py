from decimal import Decimal

from pydantic import BaseModel, Field


class OrderIn(BaseModel):
    customer_id: int
    total: Decimal = Field(..., description="Two decimal places")
    status: str = "open"


class OrderOut(OrderIn):
    id: int
