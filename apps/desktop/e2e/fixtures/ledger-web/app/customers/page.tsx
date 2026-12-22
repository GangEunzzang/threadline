"use client";

import { useQuery } from "@tanstack/react-query";
import { customers } from "../../src/api/customers";

export default function Customers() {
  const list = useQuery({ queryKey: ["customers"], queryFn: customers.list });
  return (
    <main>
      <h1>Customers</h1>
      <button onClick={() => customers.create("New customer", "new@example.com")}>Add</button>
      <ul>
        {list.data?.map((c) => (
          <li key={c.id}>{c.name}</li>
        ))}
      </ul>
    </main>
  );
}
