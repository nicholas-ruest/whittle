import "./style.css";
import { load, refusalsFor, viewStep } from "./core";
import { el, renderCode, revealError, type Mode } from "./render";
import { Workspace } from "./workspace";

const SAMPLES = [
  { id: "orchard-inventory", label: "Orchard inventory" },
  { id: "print-shop-queue", label: "Print shop queue" },
  { id: "tide-station", label: "Tide station" },
];
const PASSES: Record<string, string> = {
  original: "Starting file", nominate: "Kept what the error points to", comments: "Removed comments", items: "Removed items",
  members: "Removed fields or arms", statements: "Removed statements",
  "hollow-bodies": "Emptied function bodies", lines: "Removed lines",
};

const $ = <T extends HTMLElement = HTMLElement>(id: string): T => {
  const node = document.getElementById(id);
  if (!node) throw new Error(`missing #${id}`);
  return node as T;
};

const space = new Workspace();
let step = 0;
let mode: Mode = window.matchMedia("(max-width: 860px)").matches ? "diff" : "split";
let timer: number | undefined;
let server: { toolchain: string } | null = null;

function notice(message: string, tone: "info" | "error" = "info"): void {
  const node = $("notice");
  node.textContent = message;
  node.dataset["tone"] = tone;
}

function stopReplay(): void {
  window.clearInterval(timer);
  timer = undefined;
  $("replay").textContent = "Replay";
}

function renderSignature(): void {
  const s = space.current!.summary;
  const box = $("signature");
  const head = el("p", "sig-head");
  head.append(el("strong", "code-chip", s.code ?? "error"), el("span", "sig-message", s.message));
  const meta = el("p", "sig-meta", `Kept at every step · ${s.toolchain} · edition ${s.edition} · ${s.policy.toLowerCase()} match`);
  box.replaceChildren(head, meta);
}

function renderHistory(): void {
  const steps = space.current!.summary.steps;
  const most = steps[0]!.bytes;
  const items = steps.map((s, i) => {
    const button = el("button", "step");
    button.type = "button";
    if (i === step) button.setAttribute("aria-current", "step");
    button.append(el("span", "step-name", PASSES[s.pass] ?? s.pass), el("span", "step-size", `${s.lines} lines`));
    const bar = document.createElement("meter");
    bar.max = most;
    bar.value = s.bytes;
    bar.setAttribute("aria-label", `${s.bytes} of ${most} bytes remain`);
    button.append(bar);
    button.addEventListener("click", () => { stopReplay(); show(i); });
    const li = el("li");
    li.append(button);
    return li;
  });
  const list = $("history");
  // Rebuilding the list would otherwise drop keyboard focus onto the page.
  const hadFocus = list.contains(document.activeElement);
  list.replaceChildren(...items);
  if (hadFocus) list.querySelector<HTMLElement>("[aria-current]")?.focus({ preventScroll: true });
}

function show(next: number): void {
  const current = space.current;
  if (!current) return;
  const steps = current.summary.steps;
  step = Math.max(0, Math.min(next, steps.length - 1));
  const v = viewStep(current.bundle, step);
  renderCode($("code"), v.rows, mode);
  revealError($("code"));
  const lines = steps[step]!.lines;
  $("code-title").textContent = step === 0 ? `Original, ${lines} lines` : `${steps[0]!.lines} lines down to ${lines}`;
  renderHistory();
  $<HTMLButtonElement>("prev").disabled = step === 0;
  $<HTMLButtonElement>("next").disabled = step === steps.length - 1;
  const active = $("history").querySelector<HTMLElement>("[aria-current]");
  const list = $("history");
  if (active && list.scrollHeight > list.clientHeight) list.scrollTop = active.offsetTop - list.clientHeight / 2;
  if (active && list.scrollWidth > list.clientWidth) list.scrollLeft += active.getBoundingClientRect().left - list.getBoundingClientRect().left - list.clientWidth / 2;
  for (const b of document.querySelectorAll<HTMLButtonElement>("button[data-mode]")) b.setAttribute("aria-pressed", String(b.dataset["mode"] === mode));
  space.save(step);
}

function render(at?: number): void {
  const loaded = space.current;
  $("workspace").hidden = !loaded;
  $("empty").hidden = !!loaded;
  $("back").hidden = !space.canUndo;
  for (const b of $("samples").querySelectorAll("button")) b.setAttribute("aria-pressed", String(b.dataset["id"] === loaded?.id));
  if (!loaded) return;
  renderSignature();
  $("workspace").hidden = false;
  show(at ?? loaded.summary.steps.length - 1);
}

async function openSample(id: string, at?: number): Promise<void> {
  stopReplay();
  try {
    const response = await fetch(`./samples/${id}.json`);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    space.accept(id, await response.text());
    notice("");
    render(at);
  } catch (error) {
    notice(`Could not load that example (${(error as Error).message}). Check your connection and try again.`, "error");
    if (!space.current) $("empty").hidden = false;
  }
}

async function importFile(file: File): Promise<void> {
  stopReplay();
  try {
    if (file.size > 8 * 1024 * 1024) throw new Error("bundle exceeds 8 MiB");
    let text = await file.text();
    if (server) {
      const response = await fetch("./api/import", { method: "POST", headers: { "Content-Type": "application/json" }, body: text });
      const body = await response.text();
      if (!response.ok) throw new Error((JSON.parse(body) as { error: string }).error);
      text = body;
    }
    space.accept("imported", text);
    notice(server ? "Imported and recompiled on this machine." : "Imported. The trace is internally consistent; it was not recompiled in this browser.");
    render();
  } catch (error) {
    notice(`Import refused: ${(error as Error).message}. ${space.current ? "Your current reduction is unchanged." : ""}`, "error");
  }
}

function checkSource(): string[] {
  const source = $<HTMLTextAreaElement>("source").value;
  const found = source ? refusalsFor(source) : [];
  $("refusals").replaceChildren(...found.map((f) => el("li", "", f)));
  return found;
}

async function runOwn(): Promise<void> {
  const source = $<HTMLTextAreaElement>("source").value;
  if (!source.trim()) return notice("Paste a failing Rust file first.", "error");
  if (checkSource().length) return notice("This file cannot be reduced as written. See the reasons under the editor.", "error");
  if (!server) return notice("This hosted page has no compiler. Run the Whittle server locally to reduce your file.", "error");
  const run = $<HTMLButtonElement>("run");
  run.disabled = true;
  notice("Reducing. Each candidate is compiled, so this can take a minute.");
  try {
    const edition = $<HTMLSelectElement>("edition").value;
    const response = await fetch("./api/reduce", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ source, edition }) });
    const body = await response.text();
    if (!response.ok) throw new Error((JSON.parse(body) as { error: string }).error);
    space.accept("imported", body);
    $("own").hidden = true;
    notice("Reduced. The same error is still there.");
    render();
    $("code").focus();
  } catch (error) {
    notice(`${(error as Error).message}. ${space.current ? "Your current reduction is unchanged." : ""}`, "error");
  } finally {
    run.disabled = false;
  }
}

async function copy(text: string, what: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    notice(`${what} copied.`);
  } catch {
    notice("The browser blocked the clipboard. Download the bundle instead.", "error");
  }
}

function wire(): void {
  $("samples").replaceChildren(...SAMPLES.map((s) => {
    const b = el("button", "tab", s.label);
    b.type = "button";
    b.dataset["id"] = s.id;
    b.addEventListener("click", () => void openSample(s.id));
    return b;
  }));
  $("prev").addEventListener("click", () => { stopReplay(); show(step - 1); });
  $("next").addEventListener("click", () => { stopReplay(); show(step + 1); });
  $("replay").addEventListener("click", () => {
    if (timer !== undefined) return stopReplay();
    const last = space.current!.summary.steps.length - 1;
    show(0);
    $("replay").textContent = "Pause";
    timer = window.setInterval(() => { show(step + 1); if (step >= last) stopReplay(); }, 700);
  });
  for (const b of document.querySelectorAll<HTMLButtonElement>("button[data-mode]")) {
    b.addEventListener("click", () => { mode = b.dataset["mode"] as Mode; show(step); });
  }
  $<HTMLInputElement>("import").addEventListener("change", (event) => {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    if (file) void importFile(file);
    input.value = "";
  });
  $("back").addEventListener("click", () => { stopReplay(); space.undo(); notice("Previous reduction restored."); render(); $("import").focus(); });
  $("open-own").addEventListener("click", () => { $("own").hidden = false; $("source").focus(); });
  const closeOwn = (): void => { $("own").hidden = true; $("open-own").focus(); };
  $("close-own").addEventListener("click", closeOwn);
  $("own").addEventListener("keydown", (event) => { if (event.key === "Escape") closeOwn(); });
  $("source").addEventListener("input", () => void checkSource());
  $("run").addEventListener("click", () => void runOwn());
  $("restore-sample").addEventListener("click", () => void openSample(SAMPLES[0]!.id));
  $("copy-issue").addEventListener("click", () => void copy(space.current!.summary.issue, "Issue text"));
  $("copy-script").addEventListener("click", () => void copy(space.current!.summary.script, "Script"));
  $("download").addEventListener("click", () => {
    const link = el("a");
    link.href = URL.createObjectURL(new Blob([space.current!.bundle], { type: "application/json" }));
    link.download = "whittle-bundle.json";
    link.click();
    URL.revokeObjectURL(link.href);
  });
}

async function findServer(): Promise<{ toolchain: string } | null> {
  // Only a loopback host can have the compiler service next to it.
  if (!["localhost", "127.0.0.1"].includes(location.hostname)) return null;
  try {
    const response = await fetch("./api/state");
    return response.ok ? ((await response.json()) as { toolchain: string }) : null;
  } catch { return null; }
}

async function start(): Promise<void> {
  await load();
  wire();
  server = await findServer();
  $("own-help").textContent = server
    ? `Runs ${server.toolchain} on this machine. Files that read other files or load macros are refused. This is screening, not a sandbox: only reduce code you would compile.`
    : "This hosted page cannot run a compiler. You can check a file against the intake rules here; to reduce it, clone the source and run: cargo run --release -p wh-server";
  const saved = space.saved();
  let damaged = false;
  if (saved?.imported) {
    try {
      space.accept("imported", saved.imported);
      return render(saved.step);
    } catch {
      damaged = true;
    }
  }
  const known = SAMPLES.find((s) => s.id === saved?.id);
  await openSample((known ?? SAMPLES[0]!).id, known ? saved?.step : undefined);
  if (damaged) notice("The saved bundle was damaged and was not restored.", "error");
}

void start().catch((error: unknown) => notice(`Whittle could not start: ${(error as Error).message}. It needs WebAssembly.`, "error"));
