// Local fixture server for S Browser QA: 127.0.0.1 only, serves this folder plus synthetic download endpoints.
import { createServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { join, normalize } from "node:path";
const DIR = import.meta.dirname;
export function serve(port = 0) {
  const srv = createServer((req, res) => {
    const u = new URL(req.url, "http://127.0.0.1");
    if (u.pathname === "/dl/report.txt") { res.writeHead(200, { "Content-Type": "text/plain", "Content-Disposition": "attachment; filename=report.txt" }); return res.end("synthetic report\n"); }
    if (u.pathname === "/dl/tool.exe") { res.writeHead(200, { "Content-Type": "application/octet-stream", "Content-Disposition": "attachment; filename=tool.exe" }); return res.end(Buffer.alloc(1024)); }
    if (u.pathname === "/dl/trav") { res.writeHead(200, { "Content-Type": "application/octet-stream", "Content-Disposition": 'attachment; filename="..\\..\\evil.txt"' }); return res.end("x"); }
    if (u.pathname === "/dl/slow.bin") {
      res.writeHead(200, { "Content-Type": "application/octet-stream", "Content-Disposition": "attachment; filename=slow.bin", "Content-Length": String(64 * 1024 * 40) });
      let n = 0; const t = setInterval(() => { if (res.destroyed || n >= 40) { clearInterval(t); res.end(); return; } res.write(Buffer.alloc(64 * 1024)); n++; }, 250);
      return;
    }
    const p = normalize(join(DIR, u.pathname === "/" ? "static.html" : u.pathname));
    if (!p.startsWith(DIR) || !existsSync(p) || !p.endsWith(".html")) { res.writeHead(404); return res.end("not found"); }
    res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" }); res.end(readFileSync(p));
  });
  return new Promise((r) => srv.listen(port, "127.0.0.1", () => r({ srv, base: `http://127.0.0.1:${srv.address().port}` })));
}
