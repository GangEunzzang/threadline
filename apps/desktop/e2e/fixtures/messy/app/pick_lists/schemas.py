from pydantic import BaseModel


class PickListIn(BaseModel):
    zone: str
    shipment_ids: list[int]


class PickList(PickListIn):
    id: int
