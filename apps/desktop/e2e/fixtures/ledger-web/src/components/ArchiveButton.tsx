"use client";

import { archiveInvoice } from "../api/invoices";

export function ArchiveButton({ id }: { id: number }) {
  return <button onClick={() => archiveInvoice(id)}>Archive</button>;
}
