import { createServer } from "node:http";
import { readFileSync } from "node:fs";

const port = Number(process.env.PORT ?? 4173);
createServer((req, res) => {
  const file = req.url === "/" ? "index.html" : req.url.slice(1);
  try {
    res.end(readFileSync(new URL(file, import.meta.url)));
  } catch {
    res.writeHead(404).end("not found");
  }
}).listen(port, () => console.log(`shop on http://localhost:${port}`));
