// Pure rules of the Developer Hub screen (unit-tested). Rust validates everything again.
import type { DevProfileInput_Deserialize as Input, DevProjectEnv_Serialize as Env, DevRunKind, DevTool } from "../../ipc/bindings";

/** One argument per line. There is no shell, so quotes and spaces are part of the argument. */
export const argLines = (s: string) => s.replace(/\r/g, "").split("\n").filter((l) => l !== "");
/** `NAME=value` per line; null when a line is not one. */
export function envLines(s: string): { name: string; value: string }[] | null {
  const out: { name: string; value: string }[] = [];
  for (const l of argLines(s)) { const i = l.indexOf("="); if (i < 1) return null; out.push({ name: l.slice(0, i).trim(), value: l.slice(i + 1) }); }
  return out;
}
export function portList(s: string): number[] | null {
  const p = s.split(/[\s,]+/).filter(Boolean).map(Number);
  return p.every((n) => Number.isInteger(n) && n > 0 && n < 65536) ? [...new Set(p)] : null;
}

const kindOf = (n: string): DevRunKind => (/^(dev|start|serve|preview|watch)\b/.test(n) ? "service" : /test|e2e|spec/.test(n) ? "test" : /build|compile|typecheck|tsc|bundle/.test(n) ? "build" : "task");
/** Profiles S can suggest from what the project says about itself. They are only filled into the form. */
export function presets(e: Env): Input[] {
  const mk = (name: string, kind: DevRunKind, tool: DevTool, args: string[], dir = "", x: Partial<Input> = {}): Input => ({ name, kind, tool, args, dir, venv: null, env: [], ports: [], parser: "none", timeoutSecs: kind === "service" ? 0 : 1800, ...x });
  const out: Input[] = [];
  const dirs = (kind: string) => e.manifests.filter((m) => m.kind === kind && !m.unreadable).map((m) => m.path.split("/").slice(0, -1).join("/"));
  const cargo = dirs("Cargo.toml"); const top = cargo.sort((a, b) => a.length - b.length)[0];
  if (top !== undefined) {
    out.push(mk("cargo test", "test", "cargo", ["test", "--workspace"], top, { parser: "cargoTest", timeoutSecs: 3600 }), mk("cargo fmt", "build", "cargo", ["fmt", "--all", "--", "--check"], top), mk("cargo clippy", "build", "cargo", ["clippy", "--workspace", "--all-targets"], top, { timeoutSecs: 3600 }));
  }
  if (e.testFrameworks.some((f) => f.toLowerCase() === "pytest")) out.push(mk("pytest", "test", "python", ["-m", "pytest"], "", { parser: "pytest", venv: e.venvs[0]?.dir ?? null }));
  const pnpm = e.managers.some((m) => m.toLowerCase() === "pnpm");
  for (const s of e.scripts) {
    // a name starting with "-" would be an option, not a script
    if (!/^[A-Za-z0-9][\w:.-]*$/.test(s.name)) continue;
    const kind = kindOf(s.name);
    const parser = kind !== "test" ? "none" : /vitest|jest/.test(s.text) ? "vitest" : /playwright/.test(s.text) ? "playwright" : /node\b.*--test/.test(s.text) ? "nodeTest" : "none";
    out.push(mk(s.name, kind, pnpm ? "pnpm" : "npm", ["run", s.name], s.dir, { parser }));
  }
  if (e.manifests.some((m) => /compose\.ya?ml$/.test(m.path) && !m.path.includes("/"))) out.push(mk("compose up", "service", "compose", ["up"]));
  return out;
}
export const GRAPHIFY: Input = { name: "graphify update", kind: "task", tool: "graphify", args: ["update", "."], dir: "", venv: null, env: [], ports: [], parser: "none", timeoutSecs: 1800 };
