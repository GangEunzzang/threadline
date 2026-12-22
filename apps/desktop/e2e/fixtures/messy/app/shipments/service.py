from app.shipments.schemas import Shipment, ShipmentIn


class ShipmentService:
    def create(self, payload: ShipmentIn) -> Shipment:
        return Shipment(id=1, state="booked", **payload.model_dump())


def get_shipment_service() -> ShipmentService:
    return ShipmentService()
