use super::FlowGraph;

/// Renders a standalone, zero-CDN interactive HTML viewer for `FlowGraph`.
pub fn render_flow_graph_html(graph: &FlowGraph) -> String {
    let raw_json = serde_json::to_string(graph).unwrap_or_else(|_| "{}".to_string());
    // Prevent any embedded `</script>` inside symbol/path strings from breaking the HTML script tag.
    let safe_json = raw_json.replace("</", "<\\/");
    HTML_TEMPLATE.replace("__FLOWGRAPH_JSON__", &safe_json)
}

const HTML_TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>VIMAI Flow Graph</title>
<style>
  :root {
    --bg: #0f141d; --panel: #171e2b; --border: #2c3850;
    --text: #ecf1f8; --muted: #93a4bd; --accent: #66d9ef;
    --entry: #4ad68e; --exit: #f7768e; --both: #ffd55a;
  }
  * { box-sizing: border-box; }
  body { margin: 0; font: 13px/1.45 ui-monospace, SFMono-Regular, Menlo, monospace; background: var(--bg); color: var(--text); height: 100vh; display: flex; flex-direction: column; overflow: hidden; }
  header { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; padding: 10px 14px; background: var(--panel); border-bottom: 1px solid var(--border); }
  header h1 { margin: 0; font-size: 14px; color: var(--accent); margin-right: 8px; }
  input[type=search] { background: var(--bg); border: 1px solid var(--border); color: var(--text); padding: 5px 9px; border-radius: 6px; min-width: 220px; }
  button { background: var(--bg); border: 1px solid var(--border); color: var(--text); padding: 4px 10px; border-radius: 6px; cursor: pointer; font: inherit; }
  button.active, button:hover { border-color: var(--accent); color: var(--accent); }
  .stats { margin-left: auto; color: var(--muted); font-size: 12px; }
  main { flex: 1; display: flex; min-height: 0; }
  #stage { flex: 1; position: relative; overflow: hidden; cursor: grab; background-image: radial-gradient(#243047 1px, transparent 1px); background-size: 24px 24px; }
  #stage.grabbing { cursor: grabbing; }
  svg { width: 100%; height: 100%; display: block; }
  .edge { stroke: #3a4c6d; stroke-width: 1.25; fill: none; opacity: 0.65; }
  .edge.hi-out { stroke: var(--accent); stroke-width: 2.2; opacity: 1; }
  .edge.hi-in { stroke: var(--entry); stroke-width: 2.2; opacity: 1; }
  .node { cursor: pointer; }
  .node rect { fill: #1c2536; stroke: #4b5e80; stroke-width: 1.5; rx: 7; }
  .node.entry rect { stroke: var(--entry); }
  .node.exit rect { stroke: var(--exit); }
  .node.both rect { stroke: var(--both); }
  .node.selected rect { stroke: #fff; stroke-width: 2.6; fill: #25344f; }
  .node.dim { opacity: 0.22; }
  .node text { fill: var(--text); font-size: 11px; pointer-events: none; }
  .node .sub { fill: var(--muted); font-size: 9.5px; }
  aside { width: 340px; max-width: 42vw; background: var(--panel); border-left: 1px solid var(--border); padding: 14px; overflow-y: auto; }
  aside h2 { margin: 0 0 6px; font-size: 14px; word-break: break-all; }
  .badge { display: inline-block; padding: 2px 7px; border-radius: 99px; font-size: 11px; margin-right: 4px; border: 1px solid var(--border); }
  .badge.entry { color: var(--entry); border-color: var(--entry); }
  .badge.exit { color: var(--exit); border-color: var(--exit); }
  .section { margin-top: 12px; }
  .section h3 { margin: 0 0 4px; font-size: 11px; text-transform: uppercase; letter-spacing: .06em; color: var(--muted); }
  .chip { display: inline-block; background: var(--bg); border: 1px solid var(--border); border-radius: 4px; padding: 2px 6px; margin: 2px 3px 2px 0; font-size: 11px; word-break: break-all; }
  .link-item { display: block; width: 100%; text-align: left; margin-bottom: 4px; padding: 4px 7px; font-size: 11px; }
  .link-item small { color: var(--muted); display: block; }
  .muted { color: var(--muted); }
  @media (min-width: 2200px) {
    aside { width: 440px; max-width: 26vw; }
    header { padding: 12px 20px; }
  }
  @media (max-width: 760px) {
    header { padding: 8px 10px; gap: 6px; }
    header h1 { width: 100%; font-size: 13px; }
    input[type=search] { flex: 1 1 100%; min-width: 0; font-size: 16px; }
    button { min-height: 36px; padding: 6px 10px; }
    .stats { margin-left: 0; width: 100%; }
    main { flex-direction: column; }
    #stage { flex: 1 1 54%; min-height: 40vh; touch-action: none; }
    aside { width: 100%; max-width: none; max-height: 44vh; border-left: none; border-top: 1px solid var(--border); padding: 10px 12px; }
  }
</style>
</head>
<body>
<header>
  <h1 id="title">VIMAI Flow Graph</h1>
  <input id="search" type="search" placeholder="Search file, function, variable, type..." />
  <button data-filter="all" class="active">All</button>
  <button data-filter="entry">Entrypoints</button>
  <button data-filter="exit">Exitpoints</button>
  <button id="zoomIn">+</button>
  <button id="zoomOut">-</button>
  <button id="fit">Fit</button>
  <button id="reset">Reset</button>
  <span class="stats" id="stats"></span>
</header>
<main>
  <div id="stage"><svg id="svg"><defs><marker id="arr" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M 0 1 L 10 5 L 0 9 z" fill="#5b739c"/></marker></defs><g id="vp"></g></svg></div>
  <aside id="inspector"><p class="muted">Click any node to inspect underlying file, functions, variables, types, linkage, entrypoint, and exitpoint.</p></aside>
</main>
<script id="graph-data" type="application/json">__FLOWGRAPH_JSON__</script>
<script>
const graph = JSON.parse(document.getElementById('graph-data').textContent);
const svg = document.getElementById('svg');
const vp = document.getElementById('vp');
const stage = document.getElementById('stage');
const inspector = document.getElementById('inspector');
document.getElementById('title').textContent = `Flow Graph — ${graph.root}`;
document.getElementById('stats').textContent = `${graph.nodes.length} files · ${graph.edges.length} links · ${graph.entrypoints.length} entry · ${graph.exitpoints.length} exit`;

const nodeW = 190, nodeH = 46;
const pos = new Map();
const byId = new Map(graph.nodes.map(n => [n.id, n]));

// Deterministic layered layout: entrypoints on left, modules middle, exitpoints right.
const cols = [[], [], []];
graph.nodes.forEach(n => {
  if (n.is_entrypoint) cols[0].push(n);
  else if (n.is_exitpoint) cols[2].push(n);
  else cols[1].push(n);
});
cols.forEach((colNodes, c) => {
  const perSubCol = Math.max(1, Math.ceil(Math.sqrt(colNodes.length) * 1.4));
  colNodes.forEach((n, idx) => {
    const sub = Math.floor(idx / perSubCol);
    const row = idx % perSubCol;
    const x = 60 + c * 360 + sub * (nodeW + 44);
    const y = 50 + row * (nodeH + 26);
    pos.set(n.id, { x, y });
  });
});

let view = { x: 0, y: 0, k: 0.9 };
let filter = 'all';
let query = '';
let selectedId = null;

function esc(s) { return String(s).replace(/[&<>"']/g, m => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[m])); }
function applyView() { vp.setAttribute('transform', `translate(${view.x},${view.y}) scale(${view.k})`); }
function matchesFilter(n) {
  if (filter === 'entry' && !n.is_entrypoint) return false;
  if (filter === 'exit' && !n.is_exitpoint) return false;
  if (!query) return true;
  const hay = [n.id, n.language, ...n.functions, ...n.variables, ...n.types].join(' ').toLowerCase();
  return hay.includes(query);
}

function render() {
  vp.innerHTML = '';
  const visible = new Set(graph.nodes.filter(matchesFilter).map(n => n.id));
  const neighbors = new Set();
  if (selectedId && byId.has(selectedId)) {
    const sel = byId.get(selectedId);
    neighbors.add(selectedId);
    sel.incoming.forEach(id => neighbors.add(id));
    sel.outgoing.forEach(id => neighbors.add(id));
  }

  for (const e of graph.edges) {
    if (!visible.has(e.from) || !visible.has(e.to)) continue;
    const a = pos.get(e.from), b = pos.get(e.to);
    if (!a || !b) continue;
    const x1 = a.x + nodeW, y1 = a.y + nodeH / 2;
    const x2 = b.x, y2 = b.y + nodeH / 2;
    const dx = Math.max(40, Math.abs(x2 - x1) * 0.45);
    const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    p.setAttribute('d', `M ${x1} ${y1} C ${x1 + dx} ${y1}, ${x2 - dx} ${y2}, ${x2} ${y2}`);
    p.setAttribute('marker-end', 'url(#arr)');
    let cls = 'edge';
    if (selectedId === e.from) cls += ' hi-out';
    else if (selectedId === e.to) cls += ' hi-in';
    p.setAttribute('class', cls);
    vp.appendChild(p);
  }

  for (const n of graph.nodes) {
    if (!visible.has(n.id)) continue;
    const pt = pos.get(n.id);
    const g = document.createElementNS('http://www.w3.org/2000/svg', 'g');
    const roleCls = n.is_entrypoint && n.is_exitpoint ? 'both' : n.is_entrypoint ? 'entry' : n.is_exitpoint ? 'exit' : '';
    const dim = selectedId && !neighbors.has(n.id) ? 'dim' : '';
    g.setAttribute('class', `node ${roleCls} ${selectedId === n.id ? 'selected' : ''} ${dim}`);
    g.setAttribute('transform', `translate(${pt.x},${pt.y})`);
    g.innerHTML = `<rect width="${nodeW}" height="${nodeH}"></rect><text x="10" y="19">${esc(n.label.slice(0, 24))}</text><text class="sub" x="10" y="35">${esc(n.language)} · fn:${n.functions.length} var:${n.variables.length} · ${n.incoming.length}→${n.outgoing.length}</text>`;
    g.addEventListener('click', (ev) => { ev.stopPropagation(); selectNode(n.id); });
    vp.appendChild(g);
  }
  applyView();
}

function chipList(title, items) {
  const body = items.length ? items.map(x => `<span class="chip">${esc(x)}</span>`).join('') : '<span class="muted">none</span>';
  return `<div class="section"><h3>${title} (${items.length})</h3>${body}</div>`;
}

function linkList(title, ids, isOut) {
  const links = graph.edges.filter(e => isOut ? e.from === selectedId && ids.includes(e.to) : e.to === selectedId && ids.includes(e.from));
  if (!links.length) return `<div class="section"><h3>${title} (0)</h3><span class="muted">none</span></div>`;
  return `<div class="section"><h3>${title} (${links.length})</h3>` + links.map(e => {
    const other = isOut ? e.to : e.from;
    const syms = e.symbols.length ? e.symbols.slice(0, 6).join(', ') : e.kind;
    return `<button class="link-item" data-jump="${esc(other)}">${esc(other)}<small>${esc(e.kind)}: ${esc(syms)}</small></button>`;
  }).join('') + `</div>`;
}

function selectNode(id) {
  selectedId = id;
  const n = byId.get(id);
  if (!n) return;
  const badges = [
    n.is_entrypoint ? `<span class="badge entry">ENTRYPOINT${n.entry_reason ? ': ' + esc(n.entry_reason) : ''}</span>` : '',
    n.is_exitpoint ? `<span class="badge exit">EXITPOINT${n.exit_reason ? ': ' + esc(n.exit_reason) : ''}</span>` : '',
  ].join('');
  inspector.innerHTML = `<h2>${esc(n.file)}</h2><div class="muted">${esc(n.language)} · ${n.lines} lines</div><div class="section">${badges}</div>`
    + linkList('Incoming (Callers / Importers)', n.incoming, false)
    + linkList('Outgoing (Calls / Imports)', n.outgoing, true)
    + chipList('Functions', n.functions)
    + chipList('Variables / Constants', n.variables)
    + chipList('Types / Structs / Classes', n.types)
    + chipList('Raw Imports', n.imports);
  inspector.querySelectorAll('[data-jump]').forEach(btn => btn.addEventListener('click', () => selectNode(btn.dataset.jump)));
  render();
}

function fitView() {
  if (!graph.nodes.length) return;
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const pt of pos.values()) {
    minX = Math.min(minX, pt.x); minY = Math.min(minY, pt.y);
    maxX = Math.max(maxX, pt.x + nodeW); maxY = Math.max(maxY, pt.y + nodeH);
  }
  const rect = stage.getBoundingClientRect();
  const w = Math.max(rect.width, 1), h = Math.max(rect.height, 1);
  const pad = window.innerWidth <= 760 ? 20 : 48;
  const k = Math.min(1.6, Math.max(0.2, Math.min((w - pad) / Math.max(maxX - minX, 1), (h - pad) / Math.max(maxY - minY, 1))));
  view = { k, x: (w - (maxX - minX) * k) / 2 - minX * k, y: (h - (maxY - minY) * k) / 2 - minY * k };
  applyView();
}
let dragging = null;
stage.addEventListener('mousedown', e => { dragging = { x: e.clientX - view.x, y: e.clientY - view.y }; stage.classList.add('grabbing'); });
window.addEventListener('mousemove', e => { if (!dragging) return; view.x = e.clientX - dragging.x; view.y = e.clientY - dragging.y; applyView(); });
window.addEventListener('mouseup', () => { dragging = null; stage.classList.remove('grabbing'); });
stage.addEventListener('touchstart', e => { if (e.touches.length === 1) { const t = e.touches[0]; dragging = { x: t.clientX - view.x, y: t.clientY - view.y }; } }, { passive: true });
stage.addEventListener('touchmove', e => { if (!dragging || e.touches.length !== 1) return; const t = e.touches[0]; view.x = t.clientX - dragging.x; view.y = t.clientY - dragging.y; applyView(); }, { passive: true });
stage.addEventListener('touchend', () => { dragging = null; });
stage.addEventListener('wheel', e => { e.preventDefault(); view.k = Math.min(2.5, Math.max(0.2, view.k * (e.deltaY < 0 ? 1.12 : 0.89))); applyView(); }, { passive: false });
document.getElementById('search').addEventListener('input', e => { query = e.target.value.trim().toLowerCase(); render(); });
document.querySelectorAll('[data-filter]').forEach(b => b.addEventListener('click', () => {
  filter = b.dataset.filter;
  document.querySelectorAll('[data-filter]').forEach(x => x.classList.toggle('active', x === b));
  render();
}));
document.getElementById('zoomIn').addEventListener('click', () => { view.k = Math.min(2.5, view.k * 1.2); applyView(); });
document.getElementById('zoomOut').addEventListener('click', () => { view.k = Math.max(0.2, view.k * 0.83); applyView(); });
document.getElementById('fit').addEventListener('click', fitView);
document.getElementById('reset').addEventListener('click', () => { selectedId = null; render(); fitView(); });
window.addEventListener('resize', fitView);
render();
fitView();
if (graph.entrypoints.length) selectNode(graph.entrypoints[0]);
</script>
</body>
</html>
"##;
