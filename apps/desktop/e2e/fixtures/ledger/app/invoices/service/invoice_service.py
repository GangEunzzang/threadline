from app.customers.entity.customer import CustomerEntity
from app.invoices.entity.invoice import InvoiceEntity
from app.notifications.adapter.mailer import Mailer


class InvoiceService:
    def __init__(self, mailer: Mailer) -> None:
        self.mailer = mailer

    async def list(self, staff) -> list[InvoiceEntity]:
        return []

    async def send(self, staff, invoice_id: int) -> InvoiceEntity:
        customer = CustomerEntity()
        await self.mailer.send(customer.email, "Your invoice")
        return InvoiceEntity()


def get_invoice_service() -> InvoiceService:
    return InvoiceService(Mailer())
