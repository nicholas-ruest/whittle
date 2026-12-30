// Typed transport to the Rust core. No rules live here.
import init, { refusals, summary, view } from "../pkg/wh_wasm.js";

export interface StepView { pass: string; checks: number; bytes: number; lines: number }
export interface Summary {
  toolchain: string; edition: string; code: string | null; message: string; anchor: string;
  policy: string; checks: number; exhausted: boolean; steps: StepView[]; issue: string; script: string;
}
export type Mark = "kept" | "removed" | "added";
export interface Row { before: number | null; after: number | null; mark: Mark; text: string; anchor: boolean }
export interface View { rows: Row[]; bytes: number; removed_lines: number }

export const load = (): Promise<unknown> => init();
export const summarise = (bundle: string): Summary => JSON.parse(summary(bundle)) as Summary;
export const viewStep = (bundle: string, step: number): View => JSON.parse(view(bundle, step)) as View;
export const refusalsFor = (source: string): string[] => JSON.parse(refusals(source)) as string[];
