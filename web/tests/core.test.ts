import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import { initSync } from "../pkg/wh_wasm.js";
import { refusalsFor, summarise, viewStep } from "../src/core";
import { Workspace } from "../src/workspace";

const sample = (name: string) => readFileSync(new URL(`../public/samples/${name}.json`, import.meta.url), "utf8");
const names = ["orchard-inventory", "print-shop-queue", "tide-station"];

beforeAll(() => { initSync({ module: readFileSync(new URL("../pkg/wh_wasm_bg.wasm", import.meta.url)) }); });

describe("recorded samples through the Rust core", () => {
  it.each(names)("%s shrinks monotonically and matches the typed contract", (name) => {
    const s = summarise(sample(name));
    expect(s.code).toMatch(/^E\d{4}$/);
    expect(Object.keys(s).sort()).toEqual(["anchor", "checks", "code", "edition", "exhausted", "issue", "message", "policy", "script", "steps", "toolchain"]);
    const sizes = s.steps.map((x) => x.bytes);
    expect(sizes).toEqual([...sizes].sort((a, b) => b - a));
    const last = viewStep(sample(name), s.steps.length - 1);
    expect(last.removed_lines).toBeGreaterThan(5);
    expect(last.rows.filter((r) => r.anchor)).toHaveLength(1);
    expect(viewStep(sample(name), 0).removed_lines).toBe(0);
  });
  it("refuses file inclusion", () => {
    expect(refusalsFor('const A: &str = include_str!("x");').join()).toContain("include_str");
    expect(refusalsFor("fn a() {}")).toEqual([]);
  });
});

describe("workspace", () => {
  it("keeps the accepted bundle when an import is tampered with, and can undo", () => {
    const space = new Workspace();
    space.accept("orchard-inventory", sample("orchard-inventory"));
    const before = space.current;
    expect(() => space.accept("imported", sample("tide-station").replace("Station", "Statiom"))).toThrow(/seal|hash/);
    expect(space.current).toBe(before);
    space.accept("imported", sample("tide-station"));
    expect(space.canUndo).toBe(true);
    space.undo();
    expect(space.current).toBe(before);
  });
});
