from sqlalchemy import Column, ForeignKey, Integer, String
from sqlalchemy.orm import DeclarativeBase


class Base(DeclarativeBase):
    pass


class ShipmentRow(Base):
    __tablename__ = "shipments"
    id = Column(Integer, primary_key=True)
    tracking_code = Column(String(40), unique=True, nullable=False)
    weight_grams = Column(Integer, nullable=False)
    state = Column(String(20), nullable=False)


class ShipmentEventRow(Base):
    __tablename__ = "shipment_events"
    id = Column(Integer, primary_key=True)
    shipment_id = Column(Integer, ForeignKey("shipments.id"), nullable=False)
    state = Column(String(20), nullable=False)
