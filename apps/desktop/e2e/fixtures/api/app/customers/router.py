from fastapi import APIRouter

router = APIRouter()

CUSTOMERS = {7: "Mina Park", 9: "Jon Ito"}


@router.get("/{customer_id}")
def read_customer(customer_id: int) -> dict:
    return {"id": customer_id, "name": CUSTOMERS.get(customer_id, "Unknown")}
