# Payments

Payments arrive from the card gateway at `POST /webhooks/card-gateway`. A refund goes back through the same gateway: `POST /api/v1/staff/payments/{payment_id}/refund`.
