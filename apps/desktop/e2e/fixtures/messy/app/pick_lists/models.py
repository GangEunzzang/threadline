from sqlalchemy import Column, Integer, String

from app.shipments.models import Base


class PickListRow(Base):
    __tablename__ = "pick_lists"
    id = Column(Integer, primary_key=True)
    zone = Column(String(8), nullable=False)
