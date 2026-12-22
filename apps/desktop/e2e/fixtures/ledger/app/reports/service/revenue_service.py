from app.invoices.entity.invoice import InvoiceEntity
from app.payments.entity.payment import PaymentEntity


class RevenueService:
    def month(self, month: str) -> int:
        return sum(p.amount_cents for p in [PaymentEntity()] if InvoiceEntity)
