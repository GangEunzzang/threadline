import { useMutation, useQuery } from "@tanstack/react-query";
import { getInvoice, listInvoices, sendInvoice, voidInvoice } from "../api/invoices";

export function useInvoices() {
  return useQuery({ queryKey: ["invoices"], queryFn: listInvoices });
}

export function useInvoice(id: number) {
  return useQuery({ queryKey: ["invoice", id], queryFn: () => getInvoice(id) });
}

export function useSendInvoice() {
  return useMutation({ mutationFn: (id: number) => sendInvoice(id) });
}

export function useVoidInvoice() {
  return useMutation({ mutationFn: (id: number) => voidInvoice(id) });
}
