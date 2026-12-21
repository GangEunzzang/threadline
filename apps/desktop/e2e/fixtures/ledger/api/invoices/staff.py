from typing import Annotated

from fastapi import APIRouter, Depends

from api.invoices.lines import router as lines_router
from app.auth.dependencies import CurrentStaff
from app.invoices.scheme.invoice import InvoiceCreateRequest, InvoiceListResponse, InvoiceResponse
from app.invoices.service.invoice_service import InvoiceService, get_invoice_service

router = APIRouter(prefix="/staff/invoices", tags=["staff-invoices"])
router.include_router(lines_router)


@router.get("", response_model=InvoiceListResponse)
async def list_invoices(staff: CurrentStaff, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> InvoiceListResponse:
    """Invoices of the staff member's office, newest first."""
    return await service.list(staff)


@router.post("", response_model=InvoiceResponse, status_code=201)
async def create_invoice(
    body: InvoiceCreateRequest,
    staff: CurrentStaff,
    service: Annotated[InvoiceService, Depends(get_invoice_service)],
) -> InvoiceResponse:
    """Drafts an invoice for a customer."""
    return await service.create(staff, body)


@router.get("/{invoice_id}", response_model=InvoiceResponse)
async def get_invoice(invoice_id: int, staff: CurrentStaff, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> InvoiceResponse:
    return await service.get(staff, invoice_id)


@router.post("/{invoice_id}/send", response_model=InvoiceResponse)
async def send_invoice(invoice_id: int, staff: CurrentStaff, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> InvoiceResponse:
    """Emails the invoice to its customer and marks it sent."""
    return await service.send(staff, invoice_id)


@router.delete("/{invoice_id}", status_code=204)
async def void_invoice(invoice_id: int, staff: CurrentStaff, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> None:
    await service.void(staff, invoice_id)
