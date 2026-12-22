from pydantic import BaseModel


class CustomerRequest(BaseModel):
    email: str
    name: str


class CustomerResponse(BaseModel):
    id: int
    email: str
