// Which bundle is open. A bundle replaces the current one only after the Rust
// core accepts it, so a bad import leaves everything as it was.
import { summarise, type Summary } from "./core";

export interface Loaded { id: string; bundle: string; summary: Summary }
const KEY = "whittle.workspace.v1";

export class Workspace {
  current: Loaded | null = null;
  private previous: Loaded | null = null;

  accept(id: string, bundle: string): Loaded {
    const next = { id, bundle, summary: summarise(bundle) };
    this.previous = this.current;
    this.current = next;
    return next;
  }
  get canUndo(): boolean { return this.previous !== null && this.current?.id === "imported"; }
  undo(): void {
    if (this.previous) { this.current = this.previous; this.previous = null; }
  }
  save(step: number): void {
    if (!this.current) return;
    const imported = this.current.id === "imported" ? this.current.bundle : null;
    try { localStorage.setItem(KEY, JSON.stringify({ id: this.current.id, step, imported })); } catch { /* storage full or blocked */ }
  }
  saved(): { id: string; step: number; imported: string | null } | null {
    try {
      const raw = localStorage.getItem(KEY);
      return raw ? (JSON.parse(raw) as { id: string; step: number; imported: string | null }) : null;
    } catch { return null; }
  }
}
