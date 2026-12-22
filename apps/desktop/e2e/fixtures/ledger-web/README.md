# Ledger web

The staff app for the ledger API: invoices, customers and the revenue dashboard.

It talks to the API at `NEXT_PUBLIC_API_URL` (see `.env.example`). Calls live in `src/api`, one file per part of the API, and screens reach them through the hooks in `src/hooks`.
