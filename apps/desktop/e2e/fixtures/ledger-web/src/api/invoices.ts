import { http } from "../lib/http";

export type Invoice = { id: number; customer: string; total_cents: number; status: "draft" | "sent" | "paid" | "void" };

export async function listInvoices(): Promise<Invoice[]> {
  const { data } = await http.get<{ items: Invoice[] }>("/staff/invoices");
  return data.items;
}

export async function getInvoice(id: number): Promise<Invoice> {
  const { data } = await http.get<Invoice>(`/staff/invoices/${id}`);
  return data;
}

export async function createInvoice(customerId: number): Promise<Invoice> {
  const { data } = await http.post<Invoice>("/staff/invoices", { customer_id: customerId });
  return data;
}

export async function sendInvoice(id: number): Promise<Invoice> {
  const { data } = await http.post<Invoice>(`/staff/invoices/${id}/send`);
  return data;
}

export async function voidInvoice(id: number): Promise<void> {
  await http.delete(`/staff/invoices/${id}`);
}

export async function archiveInvoice(id: number): Promise<void> {
  await http.post(`/staff/invoices/${id}/archive`);
}
