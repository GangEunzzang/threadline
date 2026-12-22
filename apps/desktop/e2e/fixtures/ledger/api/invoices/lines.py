from typing import Annotated

from fastapi import APIRouter, Depends

from app.auth.dependencies import CurrentStaff
from app.invoices.scheme.invoice import InvoiceLineRequest, InvoiceResponse
from app.invoices.service.invoice_service import InvoiceService, get_invoice_service

router = APIRouter(prefix="/{invoice_id}/lines")


@router.post("", response_model=InvoiceResponse)
async def add_line(invoice_id: int, body: InvoiceLineRequest, staff: CurrentStaff, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> InvoiceResponse:
    return await service.add_line(staff, invoice_id, body)


@router.delete("/{line_id}", response_model=InvoiceResponse)
async def remove_line(invoice_id: int, line_id: int, staff: CurrentStaff, service: Annotated[InvoiceService, Depends(get_invoice_service)]) -> InvoiceResponse:
    return await service.remove_line(staff, invoice_id, line_id)
