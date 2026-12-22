"use client";

import { ArchiveButton } from "../../../src/components/ArchiveButton";
import { useInvoice, useSendInvoice, useVoidInvoice } from "../../../src/hooks/useInvoices";

export default function Invoice({ params }: { params: { id: string } }) {
  const id = Number(params.id);
  const invoice = useInvoice(id);
  const send = useSendInvoice();
  const cancel = useVoidInvoice();
  return (
    <main>
      <h1>Invoice {invoice.data?.id}</h1>
      <button onClick={() => send.mutate(id)}>Send</button>
      <button onClick={() => cancel.mutate(id)}>Void</button>
      <ArchiveButton id={id} />
    </main>
  );
}
