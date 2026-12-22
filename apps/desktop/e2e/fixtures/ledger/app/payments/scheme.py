from pydantic import BaseModel


class RefundRequest(BaseModel):
    amount_cents: int
    reason: str


class PaymentResponse(BaseModel):
    id: int
    status: str


class GatewayEvent(BaseModel):
    kind: str
    payment_id: int
