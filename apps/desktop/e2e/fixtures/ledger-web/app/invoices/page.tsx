"use client";

import { useInvoices } from "../../src/hooks/useInvoices";

export default function Invoices() {
  const invoices = useInvoices();
  return (
    <main>
      <h1>Invoices</h1>
      <ul>
        {invoices.data?.map((i) => (
          <li key={i.id}>
            {i.customer} · {i.status}
          </li>
        ))}
      </ul>
    </main>
  );
}
