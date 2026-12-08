import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { useGuide } from "./guide";
import { keys } from "./queryKeys";
import { useRoute } from "./route";

export function useTrySample() {
  const client = useQueryClient();
  const setRepo = useRoute((s) => s.setRepo);
  const go = useRoute((s) => s.go);
  const openGuide = useGuide((s) => s.setOpen);
  return useMutation({
    mutationFn: () => call("sample.create"),
    onSuccess: ({ repo, feature }) => {
      void client.invalidateQueries({ queryKey: keys.recent });
      setRepo(repo);
      go({ name: "feature", id: feature });
      openGuide(true);
    },
  });
}
