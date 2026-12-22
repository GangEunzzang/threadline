from pydantic import BaseModel


class Reading(BaseModel):
    id: int
    scanner_id: str
    barcode: str
