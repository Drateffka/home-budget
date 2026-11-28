import datetime
import html
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "docs" / "backlog.md"
TARGET = ROOT / "docs" / "backlog.html"

PHASE_HEADING = re.compile(r"^## Phase (\d+): (.+?)(?:, v([\d.]+))?(?: \(([^)]+)\))?\s*$")
STATUSES = ["To do", "In progress", "In test", "Done"]


def inline(text: str) -> str:
    escaped = html.escape(text.strip(), quote=False)
    escaped = re.sub(r"`([^`]+)`", r"<code>\1</code>", escaped)
    return re.sub(r"\[([^\]]+)\]\(([^)]+)\)", r"\1", escaped)


def split_row(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def read_table(lines: list[str], start: int) -> tuple[list[dict[str, str]], int]:
    header = split_row(lines[start])
    rows = []
    index = start + 2
    while index < len(lines) and lines[index].lstrip().startswith("|"):
        cells = split_row(lines[index])
        rows.append(dict(zip(header, cells)))
        index += 1
    return rows, index


def parse(text: str) -> dict:
    lines = text.splitlines()
    phases: list[dict] = []
    tickets: list[dict] = []
    roadmap: dict[str, dict[str, str]] = {}
    ideas: list[str] = []
    section = ""
    phase: dict | None = None
    index = 0
    while index < len(lines):
        line = lines[index]
        if line.startswith("## "):
            section = line[3:].strip()
            match = PHASE_HEADING.match(line)
            phase = None
            if match:
                number, title, version, status = match.groups()
                phase = {"number": int(number), "title": title.strip(), "version": version or "", "status": status or ""}
                phases.append(phase)
            index += 1
            continue
        if line.lstrip().startswith("|") and index + 1 < len(lines) and set(lines[index + 1].replace("|", "").strip()) <= set("-: "):
            rows, index = read_table(lines, index)
            if section == "Roadmap":
                for row in rows:
                    roadmap[row.get("Phase", "")] = row
            elif section == "Bugs":
                for row in rows:
                    tickets.append({
                        "key": row.get("Key", ""),
                        "title": inline(row.get("Title", "")),
                        "type": "TST",
                        "size": "",
                        "status": row.get("Status", "To do") or "To do",
                        "phase": None,
                        "details": inline(f"Found in {row.get('Found in', '-')}, fixed in {row.get('Fixed in', '-')}"),
                    })
            elif phase is not None:
                for row in rows:
                    status = row.get("Status") or "To do"
                    tickets.append({
                        "key": row.get("Key", ""),
                        "title": inline(row.get("Title", "")),
                        "type": "BBB",
                        "size": row.get("Size", "").strip("- "),
                        "status": status if status in STATUSES else "To do",
                        "phase": phase["number"],
                        "details": inline(row.get("Done when", "")),
                    })
            continue
        if section.startswith("Ideas") and line.startswith("- "):
            ideas.append(inline(line[2:]))
        index += 1
    for item in phases:
        row = roadmap.get(str(item["number"]), {})
        item["goal"] = inline(row.get("Goal", item["title"]))
        item["roadmap_status"] = row.get("Status", item["status"])
        if not item["version"] and row.get("Version", "-") != "-":
            item["version"] = row.get("Version", "")
    return {"phases": phases, "tickets": tickets, "ideas": ideas}


PAGE = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Bad Boy Budget - backlog</title>
<style>
:root {
  --bg: #F4F3EE; --surface: #FFFFFF; --surface-2: #ECEAE3; --ink: #1F2420; --muted: #5C635C;
  --line: #DEDBD2; --accent: #2F6B4F; --accent-ink: #24553E; --accent-soft: #DCE9E1; --expense: #B4572B;
  --expense-soft: #F6E3D8; --warn: #9A6B12; --warn-soft: #F5EAD2;
  --font: 'Manrope', 'Manrope Variable', system-ui, -apple-system, 'Segoe UI', sans-serif;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #151816; --surface: #1E2320; --surface-2: #2A302C; --ink: #ECEDE8; --muted: #A3AAA3;
    --line: #323934; --accent: #86C4A1; --accent-ink: #A9D8BD; --accent-soft: #22382B; --expense: #E89A6E;
    --expense-soft: #3A2A22; --warn: #E0B663; --warn-soft: #3A3222;
  }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--ink); font-family: var(--font); font-size: 14px; }
header { padding: 28px 32px 16px; display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap; }
h1 { margin: 0; font-size: 26px; letter-spacing: -0.02em; }
h2 { margin: 0 0 12px; font-size: 16px; }
.sub { color: var(--muted); font-size: 13px; margin-top: 4px; }
.counts { display: flex; gap: 8px; flex-wrap: wrap; }
.count { background: var(--surface); border: 1px solid var(--line); border-radius: 999px; padding: 6px 12px; font-size: 13px; }
.count b { font-variant-numeric: tabular-nums; }
main { padding: 0 32px 40px; display: flex; flex-direction: column; gap: 20px; }
.roadmap { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 10px; }
.phase { background: var(--surface); border: 1px solid var(--line); border-radius: 12px; padding: 12px 14px; display: flex; flex-direction: column; gap: 6px; cursor: pointer; text-align: left; font: inherit; color: inherit; }
.phase[aria-pressed="true"] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
.phase .top { display: flex; justify-content: space-between; font-size: 12px; color: var(--muted); }
.phase .goal { font-weight: 600; font-size: 13px; line-height: 1.35; }
.bar { height: 6px; border-radius: 999px; background: var(--surface-2); overflow: hidden; }
.bar span { display: block; height: 100%; background: var(--accent); border-radius: 999px; }
.filters { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
.filters select, .filters input { height: 38px; border-radius: 10px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); padding: 0 12px; font: inherit; }
.filters input { min-width: 260px; }
.seg { display: flex; padding: 3px; gap: 3px; border-radius: 10px; background: var(--surface-2); }
.seg button { border: 0; background: transparent; color: var(--muted); padding: 7px 12px; border-radius: 8px; font: inherit; cursor: pointer; }
.seg button[aria-pressed="true"] { background: var(--surface); color: var(--ink); font-weight: 600; }
.board { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 14px; align-items: start; }
.column { background: var(--surface-2); border-radius: 14px; padding: 12px; display: flex; flex-direction: column; gap: 10px; min-height: 120px; }
.column-head { display: flex; justify-content: space-between; align-items: center; font-weight: 700; padding: 2px 4px; }
.column-head span { color: var(--muted); font-weight: 600; font-variant-numeric: tabular-nums; }
.card { background: var(--surface); border: 1px solid var(--line); border-left: 4px solid var(--accent); border-radius: 10px; padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; }
.card.tst { border-left-color: var(--expense); }
.card .row { display: flex; justify-content: space-between; gap: 8px; align-items: center; }
.key { font-weight: 800; font-size: 12px; color: var(--accent-ink); letter-spacing: 0.02em; }
.tst .key { color: var(--expense); }
.title { font-weight: 600; line-height: 1.35; }
.chips { display: flex; gap: 6px; flex-wrap: wrap; }
.chip { font-size: 11px; padding: 2px 8px; border-radius: 999px; background: var(--accent-soft); color: var(--accent-ink); font-weight: 600; }
.chip.size { background: var(--surface-2); color: var(--muted); }
.chip.bug { background: var(--expense-soft); color: var(--expense); }
details { font-size: 12px; color: var(--muted); line-height: 1.45; }
summary { cursor: pointer; font-weight: 600; }
code { font-family: ui-monospace, Consolas, monospace; font-size: 11px; background: var(--surface-2); padding: 1px 4px; border-radius: 4px; }
.empty { color: var(--muted); font-size: 12px; text-align: center; padding: 10px; }
.ideas { background: var(--surface); border: 1px solid var(--line); border-radius: 14px; padding: 16px 20px; }
.ideas ul { margin: 0; padding-left: 18px; color: var(--muted); line-height: 1.7; }
@media (max-width: 1000px) { .board { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
@media (max-width: 620px) { .board { grid-template-columns: 1fr; } header, main { padding-left: 16px; padding-right: 16px; } .filters input { min-width: 0; flex: 1; } }
</style>
</head>
<body>
<header>
  <div>
    <h1>Bad Boy Budget - backlog</h1>
    <div class="sub">Generated __GENERATED__ from docs/backlog.md</div>
  </div>
  <div class="counts" id="counts"></div>
</header>
<main>
  <section>
    <h2>Roadmap</h2>
    <div class="roadmap" id="roadmap"></div>
  </section>
  <div class="filters">
    <select id="phase" aria-label="Phase"></select>
    <div class="seg" role="group" aria-label="Type">
      <button type="button" data-type="all" aria-pressed="true">All</button>
      <button type="button" data-type="BBB" aria-pressed="false">Features (BBB)</button>
      <button type="button" data-type="TST" aria-pressed="false">Bugs (TST)</button>
    </div>
    <input id="search" type="search" placeholder="Search key, title, details..." aria-label="Search">
  </div>
  <section class="board" id="board"></section>
  <section class="ideas">
    <h2>Ideas (not planned yet)</h2>
    <ul id="ideas"></ul>
  </section>
</main>
<script>
const DATA = __DATA__;
const STATUSES = ["To do", "In progress", "In test", "Done"];
const state = { phase: "all", type: "all", query: "" };
const phaseByNumber = Object.fromEntries(DATA.phases.map((p) => [p.number, p]));

function el(tag, cls, htmlText) {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (htmlText !== undefined) node.innerHTML = htmlText;
  return node;
}

function renderCounts() {
  const box = document.getElementById("counts");
  box.innerHTML = "";
  for (const status of STATUSES) {
    const n = DATA.tickets.filter((t) => t.status === status).length;
    box.appendChild(el("span", "count", status + " <b>" + n + "</b>"));
  }
}

function renderRoadmap() {
  const box = document.getElementById("roadmap");
  box.innerHTML = "";
  for (const phase of DATA.phases) {
    const items = DATA.tickets.filter((t) => t.phase === phase.number);
    const done = items.filter((t) => t.status === "Done").length;
    const share = items.length ? Math.round((done / items.length) * 100) : 0;
    const button = el("button", "phase");
    button.type = "button";
    button.setAttribute("aria-pressed", String(state.phase === String(phase.number)));
    button.innerHTML =
      '<div class="top"><span>Phase ' + phase.number + "</span><span>" + (phase.version ? "v" + phase.version : "-") + "</span></div>" +
      '<div class="goal">' + phase.goal + "</div>" +
      '<div class="bar"><span style="width:' + share + '%"></span></div>' +
      '<div class="top"><span>' + phase.roadmap_status + "</span><span>" + done + "/" + items.length + "</span></div>";
    button.addEventListener("click", () => {
      state.phase = state.phase === String(phase.number) ? "all" : String(phase.number);
      document.getElementById("phase").value = state.phase;
      render();
    });
    box.appendChild(button);
  }
}

function matches(ticket) {
  if (state.type !== "all" && ticket.type !== state.type) return false;
  if (state.phase !== "all" && String(ticket.phase) !== state.phase) return false;
  if (!state.query) return true;
  const text = (ticket.key + " " + ticket.title + " " + ticket.details).toLowerCase();
  return text.includes(state.query);
}

function card(ticket) {
  const node = el("article", "card" + (ticket.type === "TST" ? " tst" : ""));
  const phase = ticket.phase !== null ? phaseByNumber[ticket.phase] : null;
  const chips = [];
  if (ticket.type === "TST") chips.push('<span class="chip bug">Bug</span>');
  if (phase) chips.push('<span class="chip">Phase ' + phase.number + (phase.version ? " · v" + phase.version : "") + "</span>");
  if (ticket.size) chips.push('<span class="chip size">' + ticket.size + "</span>");
  node.innerHTML =
    '<div class="row"><span class="key">' + ticket.key + '</span><div class="chips">' + chips.join("") + "</div></div>" +
    '<div class="title">' + ticket.title + "</div>" +
    (ticket.details ? "<details><summary>" + (ticket.type === "TST" ? "Details" : "Done when") + "</summary>" + ticket.details + "</details>" : "");
  return node;
}

function renderBoard() {
  const board = document.getElementById("board");
  board.innerHTML = "";
  for (const status of STATUSES) {
    const items = DATA.tickets.filter((t) => t.status === status && matches(t));
    const column = el("div", "column");
    column.appendChild(el("div", "column-head", status + " <span>" + items.length + "</span>"));
    if (items.length === 0) column.appendChild(el("div", "empty", "Nothing here"));
    for (const ticket of items) column.appendChild(card(ticket));
    board.appendChild(column);
  }
}

function render() {
  renderCounts();
  renderRoadmap();
  renderBoard();
}

const select = document.getElementById("phase");
select.appendChild(new Option("All phases", "all"));
for (const phase of DATA.phases) select.appendChild(new Option("Phase " + phase.number + ": " + phase.title + (phase.version ? " (v" + phase.version + ")" : ""), String(phase.number)));
select.addEventListener("change", () => { state.phase = select.value; render(); });
for (const button of document.querySelectorAll(".seg button")) {
  button.addEventListener("click", () => {
    state.type = button.dataset.type;
    for (const other of document.querySelectorAll(".seg button")) other.setAttribute("aria-pressed", String(other === button));
    render();
  });
}
document.getElementById("search").addEventListener("input", (event) => { state.query = event.target.value.trim().toLowerCase(); render(); });
document.getElementById("ideas").innerHTML = DATA.ideas.map((idea) => "<li>" + idea + "</li>").join("");
render();
</script>
</body>
</html>
"""


def main() -> None:
    data = parse(SOURCE.read_text(encoding="utf-8"))
    payload = json.dumps(data, ensure_ascii=False).replace("</", "<\\/")
    generated = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    TARGET.write_text(PAGE.replace("__DATA__", payload).replace("__GENERATED__", generated), encoding="utf-8", newline="\n")
    print(f"{TARGET} written: {len(data['phases'])} phases, {len(data['tickets'])} tickets, {len(data['ideas'])} ideas")


if __name__ == "__main__":
    main()
