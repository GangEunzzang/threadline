from sqlalchemy import ForeignKey, String
from sqlalchemy.orm import Mapped, mapped_column, relationship

from core.database import Base


class InvoiceEntity(Base):
    """One invoice sent to a customer."""

    __tablename__ = "invoices"

    id: Mapped[int] = mapped_column(primary_key=True)
    customer_id: Mapped[int] = mapped_column(ForeignKey("customers.id"))
    status: Mapped[str] = mapped_column(String(20))
    total_cents: Mapped[int] = mapped_column()

    customer: Mapped["CustomerEntity"] = relationship(back_populates="invoices")
    lines: Mapped[list["InvoiceLineEntity"]] = relationship(back_populates="invoice")
