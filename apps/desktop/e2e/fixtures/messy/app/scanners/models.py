from sqlalchemy import Column, Integer, String

from app.shipments.models import Base


class ReadingRow(Base):
    __tablename__ = "scanner_readings"
    id = Column(Integer, primary_key=True)
    scanner_id = Column(String(20), nullable=False)
    barcode = Column(String(64), nullable=False)
