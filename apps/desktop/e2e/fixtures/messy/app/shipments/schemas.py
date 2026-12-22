from enum import Enum

from pydantic import BaseModel, Field


class ShipmentState(str, Enum):
    booked = "booked"
    packed = "packed"
    delivered = "delivered"


class ShipmentIn(BaseModel):
    tracking_code: str = Field(..., description="The carrier's code")
    weight_grams: int
    note: str | None = None


class Shipment(ShipmentIn):
    id: int
    state: ShipmentState


class ShipmentFilter(BaseModel):
    state: ShipmentState | None = None
    carrier: str | None = None
