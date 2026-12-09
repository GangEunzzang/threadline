/** Agents end some replies with JSON blocks for Threadline; people read the rest. */
export function withoutBlocks(text: string): string {
  return text.replace(/```(questions|criteria|suggestions|pins)[\s\S]*?```/g, "").trim();
}
