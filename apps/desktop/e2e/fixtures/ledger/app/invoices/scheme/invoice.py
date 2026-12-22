from pydantic import BaseModel


class InvoiceLineRequest(BaseModel):
    description: str
    amount_cents: int


class InvoiceCreateRequest(BaseModel):
    customer_id: int
    lines: list[InvoiceLineRequest]


class InvoiceResponse(BaseModel):
    id: int
    status: str
    total_cents: int


class InvoiceListResponse(BaseModel):
    items: list[InvoiceResponse]
