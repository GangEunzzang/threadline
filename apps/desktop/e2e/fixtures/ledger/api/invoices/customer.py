from typing import Annotated

from fastapi import APIRouter, Depends

from app.auth.dependencies import CurrentCustomer
from app.invoices.scheme.invoice import InvoiceListResponse, InvoiceResponse
from app.invoices.service.invoice_service import InvoiceService, get_invoice_service

router = APIRouter(prefix="/customer/invoices", tags=["customer-invoices"])


@router.get("", response_model=InvoiceListResponse)
async def list_my_invoices(customer: CurrentCustomer, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> InvoiceListResponse:
    return await service.list_for(customer)


@router.get("/{invoice_id}/pdf")
async def download_invoice(invoice_id: int, customer: CurrentCustomer, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> bytes:
    return await service.pdf(customer, invoice_id)
