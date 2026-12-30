// Presentation of rows returned by the Rust diff. Text only, never innerHTML.
import type { Row } from "./core";

export type Mode = "split" | "diff" | "result";

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text = ""): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text) node.textContent = text;
  return node;
}

const spoken: Record<Row["mark"], string> = { kept: "", removed: "removed: ", added: "added: " };

function cell(row: Row | null, side: "before" | "after" | "both"): HTMLElement {
  if (!row) return el("div", "line blank");
  const line = el("div", `line ${row.mark}${row.anchor ? " anchor" : ""}`);
  const number = side === "before" ? row.before : side === "after" ? row.after : (row.after ?? row.before);
  const gutter = el("span", "num", number === null ? "" : String(number));
  gutter.setAttribute("aria-hidden", "true");
  const sign = el("span", "sign", row.mark === "removed" ? "−" : row.mark === "added" ? "+" : " ");
  sign.setAttribute("aria-hidden", "true");
  const code = el("code", "", row.text || " ");
  if (spoken[row.mark]) line.append(el("span", "visually-hidden", spoken[row.mark]));
  if (row.anchor) line.append(el("span", "visually-hidden", "error is reported here: "));
  line.append(gutter, sign, code);
  return line;
}

export function renderCode(target: HTMLElement, rows: Row[], mode: Mode): void {
  target.dataset["mode"] = mode;
  if (mode === "split") {
    // One grid row per source line keeps both sides aligned when lines wrap.
    const head = el("div", "pair head");
    head.append(el("h3", "", "Original"), el("h3", "", "At this step"));
    const pairs = rows.map((row) => {
      const pair = el("div", "pair");
      pair.append(cell(row.mark === "added" ? null : row, "before"), cell(row.mark === "removed" ? null : row, "after"));
      return pair;
    });
    target.replaceChildren(head, ...pairs);
    return;
  }
  const pane = el("div", "pane");
  for (const row of rows) {
    if (mode === "diff") pane.append(cell(row, "before"));
    else if (row.mark !== "removed") pane.append(cell(row, "after"));
  }
  target.replaceChildren(pane);
}

/** Scrolls the code panel, not the page, so the preserved error is in view. */
export function revealError(target: HTMLElement): void {
  const line = target.querySelector<HTMLElement>(".line.anchor");
  if (!line) return;
  const offset = line.getBoundingClientRect().top - target.getBoundingClientRect().top + target.scrollTop;
  target.scrollTop = offset - target.clientHeight / 2;
}
