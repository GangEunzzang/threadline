from typing import Annotated

from fastapi import Depends, Header


class Staff:
    id: int
    name: str


class Customer:
    id: int
    email: str


def get_current_staff(authorization: Annotated[str, Header()]) -> Staff:
    return Staff()


def get_current_customer(authorization: Annotated[str, Header()]) -> Customer:
    return Customer()


def verify_webhook_signature(signature: Annotated[str, Header(alias="X-Signature")]) -> None:
    return None


CurrentStaff = Annotated[Staff, Depends(get_current_staff)]
CurrentCustomer = Annotated[Customer, Depends(get_current_customer)]
