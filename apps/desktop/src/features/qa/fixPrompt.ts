const KEEP = 4000;

export function fixPrompt(command: string, output: string): string {
  const tail = output.length > KEEP ? `…${output.slice(-KEEP)}` : output;
  return `The checks failed when I ran \`${command}\`. Fix the failures, then run the command yourself to confirm it passes.\n\nOutput:\n\`\`\`\n${tail}\n\`\`\``;
}
