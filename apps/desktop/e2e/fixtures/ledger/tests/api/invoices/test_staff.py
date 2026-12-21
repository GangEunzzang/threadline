def test_lists_invoices(client):
    assert client.get("/api/v1/staff/invoices").status_code == 200


def test_creates_an_invoice(client):
    assert client.post("/api/v1/staff/invoices", json={"customer_id": 1, "lines": []}).status_code == 201
