import { API_URL } from "../lib/http";

export async function revenue(): Promise<{ month: string; cents: number }[]> {
  const res = await fetch(`${API_URL}/staff/reports/revenue`, { credentials: "include" });
  return res.json();
}

export async function overdue(): Promise<{ invoice_id: number; days: number }[]> {
  const res = await fetch(`${API_URL}/staff/reports/overdue`, { credentials: "include" });
  return res.json();
}
