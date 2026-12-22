import { http } from "../lib/http";

export type Customer = { id: number; name: string; email: string };

export const customers = {
  list: async (): Promise<Customer[]> => (await http.get<Customer[]>("/staff/customers")).data,
  create: async (name: string, email: string): Promise<Customer> => (await http.post<Customer>("/staff/customers", { name, email })).data,
  rename: async (id: number, name: string): Promise<Customer> => (await http.patch<Customer>(`/staff/customers/${id}`, { name })).data,
};
