from fastapi import APIRouter

from app.auth.dependencies import CurrentStaff
from app.customers.scheme import CustomerRequest, CustomerResponse

router = APIRouter(prefix="/staff/customers", tags=["staff-customers"])


@router.get("", response_model=list[CustomerResponse])
async def list_customers(staff: CurrentStaff) -> list[CustomerResponse]:
    return []


@router.post("", response_model=CustomerResponse, status_code=201)
async def create_customer(body: CustomerRequest, staff: CurrentStaff) -> CustomerResponse:
    return CustomerResponse(id=1, email=body.email)


@router.patch("/{customer_id}", response_model=CustomerResponse)
async def update_customer(customer_id: int, body: CustomerRequest, staff: CurrentStaff) -> CustomerResponse:
    return CustomerResponse(id=customer_id, email=body.email)
