# Invoices

Staff draft an invoice with `POST /api/v1/staff/invoices`, add lines with `POST /api/v1/staff/invoices/{invoice_id}/lines` and send it with `POST /api/v1/staff/invoices/{invoice_id}/send`. Customers read theirs at `GET /api/v1/customer/invoices`.

Rows live in the `invoices` and `invoice_lines` tables. A sent invoice is never edited: void it with `DELETE /api/v1/staff/invoices/{invoice_id}` and draft a new one.
