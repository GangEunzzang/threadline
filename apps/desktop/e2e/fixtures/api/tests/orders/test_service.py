from app.orders import service


def test_paid_orders_only():
    assert [o.id for o in service.find_orders("paid")] == [1, 3]


def test_missing_order_is_none():
    assert service.get_order(99) is None
