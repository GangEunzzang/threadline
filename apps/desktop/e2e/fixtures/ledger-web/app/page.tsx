"use client";

import { useQuery } from "@tanstack/react-query";
import { overdue, revenue } from "../src/api/reports";

export default function Dashboard() {
  const months = useQuery({ queryKey: ["revenue"], queryFn: revenue });
  const late = useQuery({ queryKey: ["overdue"], queryFn: overdue });
  return (
    <main>
      <h1>Dashboard</h1>
      <p>{months.data?.length ?? 0} months of revenue</p>
      <p>{late.data?.length ?? 0} overdue invoices</p>
    </main>
  );
}
