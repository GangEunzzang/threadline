def test_lists_my_invoices(client):
    assert client.get("/api/v1/customer/invoices").status_code == 200
