// One run's result page. It reads the bundle in the page (runview's result.json) and asks the network for nothing.
// Every word of the run is set as text, never as HTML.
"use strict";
(function () {
  const B = JSON.parse(document.getElementById("bundle").textContent);
  const main = document.getElementById("main");
  const nav = document.getElementById("nav");

  // ---- helpers
  function h(tag, attrs) {
    const el = document.createElement(tag);
    if (attrs) for (const k of Object.keys(attrs)) {
      const v = attrs[k];
      if (v === null || v === undefined || v === false) continue;
      if (k === "text") el.textContent = v;
      else if (k === "on") for (const e of Object.keys(v)) el.addEventListener(e, v[e]);
      else if (k === "class") el.className = v;
      else el.setAttribute(k, v === true ? "" : v);
    }
    for (let i = 2; i < arguments.length; i++) add(el, arguments[i]);
    return el;
  }
  function add(el, c) {
    if (c === null || c === undefined || c === false) return;
    if (Array.isArray(c)) { for (const x of c) add(el, x); return; }
    el.appendChild(typeof c === "string" || typeof c === "number" ? document.createTextNode(String(c)) : c);
  }
  const SVG = "http://www.w3.org/2000/svg";
  function s(tag, attrs) {
    const el = document.createElementNS(SVG, tag);
    if (attrs) for (const k of Object.keys(attrs)) {
      if (k === "text") el.textContent = attrs[k];
      else if (k === "on") for (const e of Object.keys(attrs[k])) el.addEventListener(e, attrs[k][e]);
      else el.setAttribute(k, attrs[k]);
    }
    for (let i = 2; i < arguments.length; i++) if (arguments[i]) el.appendChild(arguments[i]);
    return el;
  }
  function fmt(x, d) {
    if (x === null || x === undefined || x === "") return "";
    if (typeof x !== "number") return String(x);
    if (d === undefined) d = Math.abs(x) >= 100 ? 0 : Math.abs(x) >= 10 ? 1 : 2;
    return x.toLocaleString("en-CA", { minimumFractionDigits: 0, maximumFractionDigits: d });
  }
  function pct(x, d) { return x === null || x === undefined ? "" : fmt(x * 100, d === undefined ? 1 : d) + " %"; }
  function money(x) {
    if (typeof x !== "number") return "";
    if (x >= 1e6) return "US$" + fmt(x / 1e6, 2) + "M";
    if (x >= 1e3) return "US$" + fmt(x / 1e3, 0) + "k";
    return "US$" + fmt(x, 0);
  }
  function short(sum) { return (sum || "").slice(0, 12); }
  function verdict(v) { return h("span", { class: "verdict " + (v || "said"), text: v === "pass" ? "pass" : v === "fail" ? "fail" : v || "said" }); }
  // runview fills a block's sentence with the device file's figures before the page is made.
  function fill(text) { return String(text || ""); }

  // ---- indexes
  const finding = {}; // id -> {f, st}
  for (const st of B.stations) for (const f of st.findings) finding[f.id] = { f: f, st: st };
  const part = {}; for (const p of B.parts) part[p.ref] = p;
  const net = {}; for (const n of B.nets) net[n.name] = n;
  const block = {}; for (const b of B.blocks) block[b.id] = b;
  const about = {}; for (const c of B.catalogue) if (c && c.id) about[c.id] = c;
  const bad = (ids) => ids.filter((id) => finding[id] && finding[id].f.holds === false);
  const onBadNet = {}; // ref -> the failing nets it touches
  for (const n of B.nets) if (bad(n.findings).length) for (const m of n.pins) { const r = m.split(".")[0]; (onBadNet[r] = onBadNet[r] || []).push(n.name); }
  const partFails = (p) => bad(p.findings).length > 0 || !!onBadNet[p.ref];
  const isDefault = (st) => !st.profile || st.profile === (B.run.profiles || [])[0];

  // ---- the drawer: one thing at a time, with a way back
  const drawer = document.getElementById("drawer");
  const body = document.getElementById("drawer-body");
  const history = [];
  function open(kind, key, back) {
    if (!back) history.push([kind, key]);
    body.textContent = "";
    add(body, (DETAIL[kind] || (() => h("p", { text: "Nothing to show." })))(key));
    drawer.hidden = false;
    body.scrollTop = 0;
    document.getElementById("back").hidden = history.length < 2;
    highlight(kind, key);
  }
  document.getElementById("close").addEventListener("click", function () { drawer.hidden = true; history.length = 0; highlight(); });
  document.getElementById("back").addEventListener("click", function () {
    history.pop();
    const last = history[history.length - 1];
    if (last) open(last[0], last[1], true);
  });
  document.addEventListener("keydown", function (e) { if (e.key === "Escape") { drawer.hidden = true; history.length = 0; highlight(); } });

  function onChip(key) {
    // A finding stands on "part:K1", "net:LG" or "device".
    if (key.startsWith("part:")) return h("button", { class: "chip", text: key.slice(5), on: { click: () => open("part", key.slice(5)) } });
    if (key.startsWith("net:")) return h("button", { class: "chip", text: key.slice(4), on: { click: () => open("net", key.slice(4)) } });
    return h("span", { class: "chip quiet", text: key });
  }
  function room(f) {
    if (typeof f.headroom !== "number") return null;
    const w = Math.max(0, Math.min(1, f.headroom));
    return h("span", { class: "room" + (f.headroom < 0.1 ? " low" : ""), title: "headroom " + pct(f.headroom) }, h("i", { style: "width:" + (w * 100).toFixed(1) + "%" }));
  }
  function findingRow(id, withStation) {
    const x = finding[id]; if (!x) return null;
    const f = x.f;
    return h("tr", { class: "go" + (f.holds === false ? " bad" : ""), on: { click: () => open("finding", id) } },
      withStation ? h("td", null, h("b", { text: x.st.base || x.st.id }), x.st.profile ? h("div", { class: "small muted", text: x.st.profile }) : null) : null,
      h("td", { text: f.what }),
      h("td", { class: "num" }, fmt(f.value), " ", h("span", { class: "muted", text: f.unit || "" })),
      h("td", { class: "num muted", text: (f.sense === "at most" ? "≤ " : f.sense === "at least" ? "≥ " : "") + fmt(f.limit) }),
      h("td", null, f.holds === false ? h("span", { class: "verdict fail", text: "fails" }) : f.holds === true ? h("span", { class: "verdict pass", text: "holds" }) : "", room(f)));
  }
  function findingTable(ids, withStation) {
    if (!ids.length) return h("p", { class: "muted small", text: "No finding names it." });
    const sorted = ids.slice().sort((a, b) => {
      const fa = finding[a] && finding[a].f, fb = finding[b] && finding[b].f;
      const ka = fa && fa.holds === false ? -1 : fa && typeof fa.headroom === "number" ? fa.headroom : 9;
      const kb = fb && fb.holds === false ? -1 : fb && typeof fb.headroom === "number" ? fb.headroom : 9;
      return ka - kb;
    });
    return h("div", { class: "wide" }, h("table", null,
      h("thead", null, h("tr", null, withStation ? h("th", { text: "Station" }) : null, h("th", { text: "What" }), h("th", { class: "num", text: "Figure" }), h("th", { class: "num", text: "Limit" }), h("th", { text: "Verdict, headroom" }))),
      h("tbody", null, sorted.map((id) => findingRow(id, withStation)))));
  }

  // ---- details
  const DETAIL = {
    part: function (ref) {
      const p = part[ref]; if (!p) return h("p", { text: "No part " + ref });
      const b = block[p.block];
      const swap = B.circular && B.circular.teardown && B.circular.teardown.swaps && B.circular.teardown.swaps[ref];
      return [h("h2", { text: ref + (p.value ? ", " + p.value : "") }),
        h("dl", { class: "kv" },
          h("dt", { text: "Block" }), h("dd", null, b ? h("button", { class: "chip", text: b.name, on: { click: () => open("block", b.id) } }) : "none"),
          h("dt", { text: "Part" }), h("dd", { text: [p.maker, p.number].filter(Boolean).join(" ") + (p.type ? " (" + p.type + ")" : "") }),
          h("dt", { text: "Land" }), h("dd", { text: p.land || "" }),
          h("dt", { text: "Source" }), h("dd", { text: (p.source || "") + (p.mark ? ", mark " + p.mark : "") }),
          h("dt", { text: "Mass" }), h("dd", { text: p.grams ? fmt(p.grams, 2) + " g, " + Object.keys(p.marks || {}).map((m) => m + " " + fmt(p.marks[m], 2) + " g").join(", ") : "not in the materials file" }),
          h("dt", { text: "Goes to" }), h("dd", { text: p.stream || (p.place ? p.place : "") }),
          onBadNet[ref] ? h("dt", { text: "On a failing net" }) : null, onBadNet[ref] ? h("dd", null, onBadNet[ref].map((nm) => h("button", { class: "chip fail", text: nm, on: { click: () => open("net", nm) } }))) : null,
          swap ? h("dt", { text: "Swap" }) : null, swap ? h("dd", { text: fmt(swap.minutes, 1) + " min, " + swap.joints + " joints: " + swap.why }) : null),
        h("h3", { text: "Pins" }),
        h("div", null, Object.keys(p.pins || {}).map((pin) => h("button", { class: "chip", on: { click: () => open("net", p.pins[pin]) } }, pin + " → " + p.pins[pin]))),
        h("h3", { text: "What the stations found on it", style: "margin-top:14px" }),
        findingTable(p.findings, true),
        Object.keys(p.stuffs || {}).length ? h("h3", { text: "What it is made of", style: "margin-top:14px" }) : null,
        h("p", { class: "small", text: Object.keys(p.stuffs || {}).sort((a, c) => p.stuffs[c] - p.stuffs[a]).map((k) => k + " " + fmt(p.stuffs[k], 3) + " g").join(", ") })];
    },
    net: function (name) {
      const n = net[name]; if (!n) return h("p", { text: "No net " + name });
      return [h("h2", { text: "Net " + name }),
        h("dl", { class: "kv" }, h("dt", { text: "Kind" }), h("dd", { text: n.kind || "" }), h("dt", { text: "Carries" }), h("dd", { text: n.amps || "" }), h("dt", { text: "Why" }), h("dd", { text: n.why || "" })),
        h("h3", { text: n.pins.length + " pins" }),
        h("div", null, n.pins.map((m) => { const r = m.split(".")[0]; return h("button", { class: "chip", text: m, on: { click: () => open("part", r) } }); })),
        h("h3", { text: "What the stations found on it", style: "margin-top:14px" }), findingTable(n.findings, true)];
    },
    block: function (id) {
      const b = block[id]; if (!b) return h("p", { text: "No block" });
      return [h("h2", { text: b.name }), h("p", { class: "lead", text: fill(b.does) }),
        h("div", null, b.parts.map((r) => h("button", { class: "chip" + (part[r] && partFails(part[r]) ? " fail" : ""), text: r, on: { click: () => open("part", r) } }))),
        h("h3", { text: "What the stations found on its parts", style: "margin-top:14px" }), findingTable(b.findings, true)];
    },
    finding: function (id) {
      const x = finding[id]; if (!x) return h("p", { text: "No finding" });
      const f = x.f, st = x.st, c = about[st.base] || {};
      const reqs = (B.requirements.rows || []).filter((r) => r.checks.some((ch) => ch.findings.indexOf(id) >= 0));
      return [h("h2", { text: f.what }),
        h("p", null, verdict(f.holds === false ? "fail" : "pass"), " ", fmt(f.value, 3), " ", f.unit || "", ", limit ", f.sense || "", " ", fmt(f.limit, 3), " ", f.unit || ""),
        typeof f.headroom === "number" ? h("p", { class: "small muted", text: "Headroom: " + pct(f.headroom) + " of the limit." }) : null,
        h("h3", { text: "Where", style: "margin-top:12px" }), h("div", null, f.on.map(onChip)),
        h("h3", { text: "Station", style: "margin-top:12px" }),
        h("p", null, h("button", { class: "chip", text: (st.base || st.id) + (st.profile ? ", " + st.profile : ""), on: { click: () => open("station", st.id) } }), " ", verdict(st.verdict)),
        c.asks ? h("p", { class: "small", text: c.asks }) : null,
        reqs.length ? h("h3", { text: "Rows of the class it answers", style: "margin-top:12px" }) : null,
        reqs.map((r) => h("button", { class: "chip", text: r.id + " " + r.title, on: { click: () => open("requirement", r.id) } }))];
    },
    station: function (id) {
      const st = B.stations.find((x) => x.id === id); if (!st) return h("p", { text: "No station" });
      const c = about[st.base] || {};
      const others = B.stations.filter((x) => x.base === st.base && x.id !== st.id);
      return [h("h2", { text: (st.base || st.id) + (st.profile ? " under " + st.profile : "") }),
        h("p", null, verdict(st.verdict), " ", st.says || ""),
        h("dl", { class: "kv" },
          c.kind ? h("dt", { text: "Kind" }) : null, c.kind ? h("dd", { text: c.kind }) : null,
          c.asks ? h("dt", { text: "Asks" }) : null, c.asks ? h("dd", { text: c.asks }) : null,
          c.rig ? h("dt", { text: "Rig it copies" }) : null, c.rig ? h("dd", { text: c.rig }) : null,
          c.standard ? h("dt", { text: "Standard's test" }) : null, c.standard ? h("dd", { text: c.standard + (c.read ? " (" + c.read + ")" : "") }) : null,
          c.of ? h("dt", { text: "Reads" }) : null, c.of ? h("dd", { text: c.of }) : null,
          c.by ? h("dt", { text: "Answered by" }) : null, c.by ? h("dd", { text: c.by }) : null,
          typeof st.seconds === "number" ? h("dt", { text: "Took" }) : null, typeof st.seconds === "number" ? h("dd", { text: fmt(st.seconds, 1) + " s" }) : null),
        findingTable(st.findings.map((f) => f.id), false),
        others.length ? h("h3", { text: "The same station, other runs", style: "margin-top:14px" }) : null,
        h("div", null, others.map((o) => h("button", { class: "chip" + (o.verdict === "fail" ? " fail" : ""), text: runLabel(o), on: { click: () => open("station", o.id) } })))];
    },
    requirement: function (id) {
      const r = (B.requirements.rows || []).find((x) => x.id === id); if (!r) return h("p", { text: "No row" });
      const src = r.source || {};
      return [h("h2", { text: r.id + " " + r.title }), h("p", { class: "lead", text: r.asks }),
        h("dl", { class: "kv" }, h("dt", { text: "Part" }), h("dd", { text: r.part }), h("dt", { text: "State" }), h("dd", { text: r.state }),
          h("dt", { text: "Holds" }), h("dd", { text: r.holds === true ? "yes" : r.holds === false ? "no" : "not judged" }),
          h("dt", { text: "Source" }), h("dd", null, src.url ? h("a", { href: src.url, rel: "noreferrer", text: (src.standard || "") + " " + (src.clause || "") }) : (src.standard || "") + " " + (src.clause || ""), src.read ? " (" + src.read + ")" : ""),
          r.how ? h("dt", { text: "How" }) : null, r.how ? h("dd", { text: r.how }) : null,
          r.to_do ? h("dt", { text: "To do" }) : null, r.to_do ? h("dd", { text: r.to_do }) : null),
        r.checks.length ? findingTable([].concat.apply([], r.checks.map((c) => c.findings)), true) : h("p", { class: "muted small", text: "No station checks this row." })];
    },
  };

  // ---- the board, drawn from the drawing server's log
  let boardSvg = null;
  function drawBoard() {
    const bd = B.board; if (!bd || !bd.parts) return null;
    const pad = 2;
    const svg = s("svg", { class: "board", viewBox: (-pad) + " " + (-pad) + " " + (bd.width + 2 * pad) + " " + (bd.height + 2 * pad), role: "img", "aria-label": "The board, " + bd.width + " by " + bd.height + " mm, each part where it was placed" });
    svg.appendChild(s("rect", { class: "outline", x: 0, y: 0, width: bd.width, height: bd.height, rx: 1 }));
    for (const r of bd.parts) {
      const ref = r[0], p = part[ref];
      const rect = s("rect", { class: "part" + (p && partFails(p) ? " bad" : ""), x: r[1], y: r[2], width: Math.max(0.4, r[3] - r[1]), height: Math.max(0.4, r[4] - r[2]), "data-ref": ref, on: { click: () => open("part", ref) } });
      rect.appendChild(s("title", { text: ref + (p && p.value ? ", " + p.value : "") }));
      svg.appendChild(rect);
      if (r[3] - r[1] > 4 && r[4] - r[2] > 2.5) svg.appendChild(s("text", { x: (r[1] + r[3]) / 2, y: (r[2] + r[4]) / 2 + 0.8, "text-anchor": "middle", text: ref }));
    }
    boardSvg = svg;
    return svg;
  }
  function highlight(kind, key) {
    if (!boardSvg) return;
    let refs = [];
    if (kind === "part") refs = [key];
    else if (kind === "block" && block[key]) refs = block[key].parts;
    else if (kind === "net" && net[key]) refs = net[key].pins.map((m) => m.split(".")[0]);
    else if (kind === "finding" && finding[key]) refs = finding[key].f.on.filter((o) => o.startsWith("part:")).map((o) => o.slice(5)).concat(
      [].concat.apply([], finding[key].f.on.filter((o) => o.startsWith("net:")).map((o) => (net[o.slice(4)] || { pins: [] }).pins.map((m) => m.split(".")[0]))));
    const on = new Set(refs);
    for (const el of boardSvg.querySelectorAll("rect.part")) el.classList.toggle("on", on.has(el.getAttribute("data-ref")));
  }

  // ---- a line chart of one or two traces
  function chart(series, opts) {
    // One unit of the drawing is one pixel of the screen it is drawn on, so its words keep their size on a phone.
    const W = Math.max(320, Math.min(1000, (main.clientWidth || 720) - 34)), H = W < 500 ? 200 : 240, L = 44, R = 10, T = 12, Bm = 28;
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    for (const sr of series) for (const p of sr.points) { if (p[0] < x0) x0 = p[0]; if (p[0] > x1) x1 = p[0]; if (p[1] < y0) y0 = p[1]; if (p[1] > y1) y1 = p[1]; }
    if (!isFinite(x0)) return h("p", { class: "muted", text: "No points." });
    if (y0 === y1) { y0 -= 1; y1 += 1; }
    const pY = (y1 - y0) * 0.06; y0 -= pY; y1 += pY;
    const X = (x) => L + (x - x0) / (x1 - x0) * (W - L - R), Y = (y) => T + (1 - (y - y0) / (y1 - y0)) * (H - T - Bm);
    const svg = s("svg", { class: "chart", viewBox: "0 0 " + W + " " + H, role: "img", "aria-label": opts.label });
    const nx = W < 500 ? 5 : 8;
    const ticks = (a, b, n) => { const step = Math.pow(10, Math.floor(Math.log10((b - a) / n))); const m = [1, 2, 5, 10].find((k) => (b - a) / (k * step) <= n) * step; const out = []; for (let v = Math.ceil(a / m) * m; v <= b; v += m) out.push(+v.toFixed(6)); return out; };
    for (const v of ticks(y0, y1, 5)) { svg.appendChild(s("line", { class: "grid", x1: L, x2: W - R, y1: Y(v), y2: Y(v) })); svg.appendChild(s("text", { x: L - 6, y: Y(v) + 4, "text-anchor": "end", text: fmt(v) })); }
    for (const v of ticks(x0, x1, nx)) svg.appendChild(s("text", { x: X(v), y: H - 10, "text-anchor": "middle", text: fmt(v) }));
    svg.appendChild(s("line", { class: "axis", x1: L, x2: W - R, y1: H - Bm, y2: H - Bm }));
    (opts.marks || []).forEach((m, i) => {
      if (m.x < x0 || m.x > x1) return;
      svg.appendChild(s("line", { class: "mark", x1: X(m.x), x2: X(m.x), y1: T, y2: H - Bm }));
      const right = X(m.x) > W - 110;
      svg.appendChild(s("text", { class: "label", x: X(m.x) + (right ? -4 : 4), y: T + 12 + 15 * i, "text-anchor": right ? "end" : "start", text: m.label }));
    });
    series.forEach((sr, i) => {
      const d = sr.points.map((p, k) => (k ? "L" : "M") + X(p[0]).toFixed(1) + " " + Y(p[1]).toFixed(1)).join("");
      svg.appendChild(s("path", { class: i ? "b" : "a", d: d }));
    });
    return h("div", null, h("div", { class: "key" }, series.map((sr, i) => h("span", null, h("i", { class: i ? "b" : "" }), sr.name)), h("span", { text: opts.unit })), svg);
  }
  function column(tr, name) {
    const i = tr.columns.indexOf(name);
    return i < 0 ? [] : tr.rows.map((r) => [r[0], r[i]]);
  }

  // ---- sections
  const SECTIONS = [];
  function runLabel(r) {
    const k = r.base || r.id;
    let rest = r.id === k ? "" : r.id.slice(k.length + 1);
    if (r.profile && rest.endsWith(r.profile)) rest = rest.slice(0, rest.length - r.profile.length).replace(/-$/, "");
    const words = [rest.replace(/-/g, " "), r.profile].filter(Boolean).join(", ");
    return words || "run";
  }
  function section(id, title, build) { SECTIONS.push({ id: id, title: title, build: build }); }

  section("score", "Score", function () {
    const sc = B.score;
    const failed = sc.gates_failed || [];
    const stages = sc.stages || [];
    const maxShare = Math.max.apply(null, stages.map((x) => x.share || 0).concat([0.01]));
    const trust = sc.trust || {};
    const pool = (trust.pool || [])[(trust.pool || []).length - 1];
    return [
      h("div", { class: "card" },
        h("div", { class: "score" },
          h("div", null, h("div", { class: "big" }, fmt(sc.score, 3), h("small", { text: " of 1" })), h("div", { class: "formula", text: "½ A + ½ Q" })),
          h("div", null,
            h("p", { text: failed.length ? "A gate failed, so the score is at most ½ however well the rest did. With every gate held it would be " + fmt(sc.if_gates_held, 3) + "." : "Every gate held, so the score is ½ plus half the stages' weighted score." }),
            h("div", { class: "facts" },
              h("div", null, h("b", { text: String(sc.A) }), "A, gates held"),
              h("div", null, h("b", { text: fmt(sc.Q, 3) }), "Q, stages weighted by dollars"),
              h("div", null, h("b", { text: String(B.findings) }), "findings"),
              h("div", null, h("b", { text: String(B.stations.length) }), "station runs")))),
        failed.map((g) => {
          const st = B.stations.find((x) => x.id === g.station);
          const fails = st ? st.findings.filter((f) => f.holds === false) : [];
          return h("div", { class: "gate" },
            h("p", null, verdict("fail"), " ", h("button", { class: "chip fail", text: g.station, on: { click: () => open("station", g.station) } }), " ", g.says || ""),
            fails.map((f) => h("p", { class: "small" }, h("button", { class: "chip", text: f.what, on: { click: () => open("finding", f.id) } }), " " + fmt(f.value, 3) + " " + (f.unit || "") + ", limit " + fmt(f.limit, 3))));
        })),
      h("div", { class: "card" },
        h("h3", { text: "Ten stages, each weighted by the dollars it puts at stake" }),
        h("p", { class: "lead small", text: "Weights for " + ((sc.weights && sc.weights.label) || "") + ", as of " + ((sc.weights && sc.weights.as_of) || "") + ". Points lost = ½ × share × (1 − S). Stage 1's S is the design's score against the reference; the twin's own catch rate is beside the score, never in it." }),
        h("div", { class: "bars" },
          h("div", { class: "bar-row head" }, h("span", { text: "Stage" }), h("span", { text: "Share of the weight" }), h("span", { class: "num", text: "S" }), h("span", { class: "num", text: "Lost" })),
          stages.map((st) => h("button", { class: "bar-row", type: "button", on: { click: () => open("stage", st.stage) } },
            h("span", null, h("b", { text: st.stage + " " }), st.title || st.name, st.S_from === "design" ? h("span", { class: "small muted", text: " · twin catches " + fmt(st.own, 2) }) : st.verdict === "fail" ? h("span", { class: "verdict fail", text: " fail" }) : null),
            h("span", { class: "track", title: pct(st.share) }, h("i", { style: "width:" + ((st.share || 0) / maxShare * 100).toFixed(1) + "%" })),
            h("span", { class: "num", text: fmt(st.S, 2) }),
            h("span", { class: "num", text: fmt(st.points, 3) }))))),
      h("div", { class: "grid" },
        h("div", { class: "card" }, h("h3", { text: "How far to trust the twin" }),
          h("p", { class: "small", text: pool ? "On the newest set of planted faults the stations caught " + (pool.faulty - pool.missed) + " of " + pool.faulty + " and refused " + pool.refused + " of " + pool.sound + " sound changes: a catch score of " + fmt(trust.catch, 3) + ". Every pass on this page is only as good as that." : "No planted faults were read." })),
        sc.design ? h("div", { class: "card" }, h("h3", { text: "The design's own figures" }),
          h("dl", { class: "kv" }, Object.keys(sc.design.figures || {}).map((k) => [h("dt", { text: k }), h("dd", { text: fmt(sc.design.figures[k], 4) })]),
            h("dt", { text: "score" }), h("dd", { text: fmt(sc.design.score, 3) + (sc.design.safety == null ? " (completeness " + fmt(sc.design.completeness, 2) : " (Bench version " + sc.design.bench_version + ", safety " + fmt(sc.design.safety, 2)) + ", index " + fmt(sc.design.index, 3) + ")" }))) : null)];
  });
  DETAIL.stage = function (k) {
    const st = (B.score.stages || []).find((x) => x.stage === k); if (!st) return h("p", { text: "No stage" });
    const d = st.dollars || {};
    return [h("h2", { text: "Stage " + st.stage + ": " + (st.title || st.name) }), h("p", null, verdict(st.verdict), " ", st.says || ""),
      h("dl", { class: "kv" },
        h("dt", { text: "S" }), h("dd", { text: fmt(st.S, 4) + (st.S_from === "design" ? " (the design's score; the stage's own " + fmt(st.own, 4) + " is the twin's catch rate)" : "") }),
        h("dt", { text: "Share" }), h("dd", { text: pct(st.share) }), h("dt", { text: "Points lost" }), h("dd", { text: fmt(st.points, 4) }),
        h("dt", { text: "Dollars" }), h("dd", { text: money(d.W) + ": do " + money(d.do) + ", fix " + money(d.fix) + ", harm " + money(d.harm) }),
        d.top ? h("dt", { text: "Heaviest task" }) : null, d.top ? h("dd", { text: d.top[1] }) : null,
        h("dt", { text: "Now" }), h("dd", { text: st.rev || "" }), h("dt", { text: "Physical" }), h("dd", { text: st.physical || "" }),
        st.finding ? h("dt", { text: "Finding" }) : null, st.finding ? h("dd", { text: st.finding }) : null,
        st.why_not_yet ? h("dt", { text: "Why not yet" }) : null, st.why_not_yet ? h("dd", { text: st.why_not_yet }) : null)];
  };

  section("blocks", "Subsystems", function () {
    return [h("p", { class: "lead", text: "The board as the drawing server placed it, and its parts in the blocks of the schematic. Tap a block or a part to see what the stations found on it; a part that a failing finding stands on, itself or through its net, is filled red." }),
      h("div", { class: "card" }, h("div", { class: "board-wrap" }, drawBoard()), h("p", { class: "note", text: B.board ? B.board.width + " × " + B.board.height + " mm, " + B.board.parts.length + " parts placed. On a phone the board scrolls sideways." : "" })),
      h("div", { class: "grid" }, B.blocks.map((b) => {
        const fails = bad(b.findings).length;
        return h("button", { class: "card", type: "button", on: { click: () => open("block", b.id) } },
          h("h3", { text: b.name }), h("p", { class: "small muted", text: b.parts.length + " parts, " + b.findings.length + " findings" + (fails ? ", " + fails + " fail" : "") }),
          h("p", { class: "small", style: "margin-top:6px", text: fill(b.does) }));
      }))];
  });

  section("parts", "Parts", function () {
    const rows = B.parts.slice().sort((a, b) => bad(b.findings).length - bad(a.findings).length || b.findings.length - a.findings.length || a.ref.localeCompare(b.ref, "en", { numeric: true }));
    const tbody = h("tbody");
    const input = h("input", { class: "search", type: "search", placeholder: "Find a part, a maker's number or a block", "aria-label": "Find a part" });
    function draw() {
      const q = input.value.trim().toLowerCase();
      tbody.textContent = "";
      for (const p of rows) {
        const hay = [p.ref, p.number, p.maker, p.type, p.value, (block[p.block] || {}).name].join(" ").toLowerCase();
        if (q && hay.indexOf(q) < 0) continue;
        const fails = bad(p.findings).length;
        tbody.appendChild(h("tr", { class: "go" + (fails ? " bad" : ""), on: { click: () => open("part", p.ref) } },
          h("td", null, h("b", { text: p.ref })), h("td", { text: (block[p.block] || {}).name || "" }),
          h("td", null, p.value || "", h("div", { class: "small muted", text: [p.maker, p.number].filter(Boolean).join(" ") })),
          h("td", { class: "num", text: p.findings.length ? p.findings.length + (fails ? " (" + fails + " fail)" : "") : "" }),
          h("td", { class: "num", text: p.grams ? fmt(p.grams, 2) : "" })));
      }
    }
    input.addEventListener("input", draw); draw();
    return [h("p", { class: "lead", text: B.parts.length + " parts in the device file. The ones that findings name come first." }), input,
      h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Part" }), h("th", { text: "Block" }), h("th", { text: "Value and maker" }), h("th", { class: "num", text: "Findings" }), h("th", { class: "num", text: "Grams" }))), tbody))];
  });

  section("nets", "Nets", function () {
    const rows = B.nets.slice().sort((a, b) => b.findings.length - a.findings.length || a.name.localeCompare(b.name));
    return [h("p", { class: "lead", text: B.nets.length + " nets. A finding on a net stands for every part on it." }),
      h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Net" }), h("th", { text: "Kind" }), h("th", { text: "Carries" }), h("th", { class: "num", text: "Pins" }), h("th", { class: "num", text: "Findings" }))),
        h("tbody", null, rows.map((n) => h("tr", { class: "go" + (bad(n.findings).length ? " bad" : ""), on: { click: () => open("net", n.name) } },
          h("td", null, h("b", { text: n.name })), h("td", { text: n.kind || "" }), h("td", { text: n.amps || "" }), h("td", { class: "num", text: String(n.pins.length) }), h("td", { class: "num", text: n.findings.length ? String(n.findings.length) : "" }))))))];
  });

  section("tests", "Tests", function () {
    const groups = {};
    for (const st of B.stations) { const k = st.base || st.id; (groups[k] = groups[k] || []).push(st); }
    const order = B.catalogue.map((c) => c.id).filter((id) => groups[id]).concat(Object.keys(groups).filter((k) => !about[k]));
    const card = (k) => {
      const runs = groups[k], c = about[k] || {};
      const fails = runs.filter((r) => r.verdict === "fail").length;
      return h("div", { class: "card" },
        h("h3", null, k, " ", h("span", { class: "small muted", text: c.kind || "" })),
        c.asks ? h("p", { class: "small", text: c.asks }) : null,
        c.rig ? h("p", { class: "small muted", text: "Rig: " + c.rig }) : c.of ? h("p", { class: "small muted", text: "Reads " + c.of + (c.by ? ", answered by " + c.by : "") }) : null,
        h("div", { style: "margin-top:6px" }, runs.slice().sort((a, b) => (a.profile || "").localeCompare(b.profile || "") || a.id.length - b.id.length).map((r) => h("button", { class: "chip " + (r.verdict === "fail" ? "fail" : r.verdict === "pass" ? "pass" : "quiet"), on: { click: () => open("station", r.id) } }, runLabel(r), " ", r.verdict === "fail" ? "fails" : r.verdict === "pass" ? "passes" : ""))),
        h("p", { class: "small muted", style: "margin-top:4px", text: runs.reduce((a, r) => a + r.findings.length, 0) + " findings" + (fails ? ", " + fails + " run" + (fails > 1 ? "s" : "") + " fail" : "") }));
    };
    const tests = order.filter((k) => (about[k] || {}).kind === "test station");
    const checks = order.filter((k) => (about[k] || {}).kind !== "test station");
    return [h("p", { class: "lead", text: "Each test station copies one laboratory rig; each design check reads files alone. A station with profiles ran once for each utility's settings. Tap a run for its findings, and a finding for the parts it stands on." }),
      h("h3", { text: tests.length + " test stations" }), h("div", { class: "grid" }, tests.map(card)),
      h("h3", { text: checks.length + " design checks and others", style: "margin-top:10px" }), h("div", { class: "grid" }, checks.map(card))];
  });

  section("requirements", "Requirements", function () {
    const rq = B.requirements || {}; const parts = rq.parts || {};
    const rows = rq.rows || [];
    return [h("p", { class: "lead", text: "The class's rows for Safe, Secure, Connected and Circular, and what judged each: a station's finding, a design the device is built to, or something left to a lab, a maker or a real unit." }),
      h("div", { class: "grid" }, Object.keys(parts).map((k) => { const p = parts[k]; return h("div", { class: "card" }, h("h3", { text: k[0].toUpperCase() + k.slice(1) }), h("p", { class: "small", text: p.asked + " rows: " + p.checked + " checked, " + p.designed + " designed to, " + p.outside + " left outside, " + p.broken + " broken, " + p.open + " open" })); })),
      h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Row" }), h("th", { text: "Asks" }), h("th", { text: "State" }), h("th", { text: "Holds" }))),
        h("tbody", null, rows.map((r) => h("tr", { class: "go" + (r.holds === false ? " bad" : ""), on: { click: () => open("requirement", r.id) } },
          h("td", null, h("b", { text: r.id }), h("div", { class: "small muted", text: r.part })), h("td", null, h("b", { text: r.title }), h("div", { class: "small", text: r.asks })), h("td", { class: "small", text: r.state }),
          h("td", { text: r.holds === true ? "yes" : r.holds === false ? "no" : "" }))))))];
  });

  section("circular", "Circularity", function () {
    const c = B.circular; if (!c) return h("p", { class: "muted", text: "No materials file." });
    const td = c.teardown || {};
    const streams = td.streams || {};
    const keys = Object.keys(streams).sort((a, b) => streams[b] - streams[a]);
    const most = Math.max.apply(null, keys.map((k) => streams[k]).concat([1]));
    const sure = c.sure || {};
    const bal = td.balance || {};
    const clean = (td.figures || []).find((f) => /out and clean/.test(f.what || ""));
    return [h("p", { class: "lead", text: (td.says || "") + " Each mass is marked K (a maker's figure), E (worked out) or ? (a guess); nothing here was weighed." }),
      h("div", { class: "card" }, h("div", { class: "facts" },
        h("div", null, h("b", { text: (td.steps || []).length + " steps, " + fmt((td.steps || []).reduce((a, x) => a + (x.seconds || 0), 0) / 60, 1) + " min" }), "to take it apart, the five-minute wait in"),
        h("div", null, h("b", { text: clean ? pct(clean.value) : pct((c.stream || {}).share) }), "out clean to a named stream" + (clean ? ", bar " + pct(clean.limit, 0) : "")),
        h("div", null, h("b", { text: "CA$" + fmt((c.worth || {}).metals_cad, 2) }), "its metals are worth"),
        h("div", null, h("b", { text: pct(sure.K) + " / " + pct(sure.E) + " / " + pct(sure["?"]) }), "of the materials file's " + fmt(c.mass, 1) + " g, K / E / ?")),
        bal.out_g ? h("p", { class: "note", text: "Mass balance: stage 2 bought " + fmt(bal.bought_g, 1) + " g for one unit, and " + fmt(bal.out_g, 1) + " g comes out of the teardown, with the cord, the earth kit, the light pipe, the label and the foam that the materials file doesn't weigh. It is not a weighing." }) : null),
      h("div", { class: "card" }, h("h3", { text: "What the teardown check found" }),
        h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "What" }), h("th", { class: "num", text: "Figure" }), h("th", { class: "num", text: "Limit" }), h("th", { text: "" }))),
          h("tbody", null, (td.figures || []).map((f) => h("tr", { class: f.holds === false ? "bad" : "" }, h("td", null, f.what, h("div", { class: "small muted", text: "mark " + (f.mark || "") })), h("td", { class: "num", text: fmt(f.value, 4) + " " + (f.unit || "") }), h("td", { class: "num muted", text: (f.sense === "at most" ? "≤ " : "≥ ") + fmt(f.limit, 3) }), h("td", null, h("span", { class: "verdict " + (f.holds ? "pass" : "fail"), text: f.holds ? "holds" : "fails" })))))))),
      h("div", { class: "card" }, h("h3", { text: "Where each gram goes, after the teardown" }),
        h("div", { class: "bars" }, keys.map((k) => h("div", { class: "bar-row", style: "grid-template-columns:minmax(120px,1.6fr) minmax(0,2fr) 64px" },
          h("span", { class: "small", text: k }), h("span", { class: "track" }, h("i", { style: "width:" + (streams[k] / most * 100).toFixed(1) + "%" })), h("span", { class: "num", text: fmt(streams[k], 1) + " g" }))))),
      h("div", { class: "card" }, h("h3", { text: (td.steps || []).length + " steps to take it apart" }),
        h("ol", { class: "steps" }, (td.steps || []).map((st) => h("li", null, h("span", null, st.what, h("div", { class: "small muted", text: [st.tool, st.fastener, st.hazard].filter(Boolean).join(" · ") })), h("span", { class: "num small", text: fmt(st.seconds, 0) + " s" + (st.out_g ? ", " + fmt(st.out_g, 0) + " g out" : "") }))))),
      h("div", { class: "grid" },
        h("div", { class: "card" }, h("h3", { text: "Parts that wear, and the time to swap each" }),
          h("div", null, Object.keys(td.swaps || {}).map((k) => h("button", { class: "chip", on: { click: () => part[k] ? open("part", k) : null } }, k + ", " + fmt(td.swaps[k].minutes, 1) + " min")))),
        h("div", { class: "card" }, h("h3", { text: "Critical minerals, by list" }),
          h("dl", { class: "kv" }, (c.critical || []).map((x) => [h("dt", { text: x.key }), h("dd", null, fmt(x.grams, 1) + " g on ", x.url ? h("a", { href: x.url, rel: "noreferrer", text: x.list }) : x.list)]))),
        h("div", { class: "card" }, h("h3", { text: "What it is made of" }),
          h("dl", { class: "kv" }, (c.stuffs || []).map((x) => [h("dt", { text: x.stuff }), h("dd", { text: fmt(x.grams, 2) + " g" })]))))];
  });

  section("firmware", "Firmware", function () {
    const fw = B.firmware || {}; const rel = fw.release || {}; const st = fw.station || {}; const trip = fw.trip || {};
    return [h("p", { class: "lead", text: "The program that runs on the chip: the proved control code with drivers, a kernel and a watchdog round it. These figures come from the chip model running the program's own bytes; nothing ran on a real chip." }),
      h("div", { class: "grid" },
        h("div", { class: "card" }, h("h3", { text: "The image" }),
          h("dl", { class: "kv" }, h("dt", { text: "Bytes" }), h("dd", { text: fmt(rel.bytes, 0) }), h("dt", { text: "sha256" }), h("dd", { class: "small", text: short(rel.sha256) }), h("dt", { text: "Built by" }), h("dd", { text: (rel.compiler || "") + " at level " + (rel.level || "") }),
            (rel.software || []).map((x) => [h("dt", { text: x.name }), h("dd", { text: x.what + (x.from ? " (" + x.from + ")" : "") })]))),
        h("div", { class: "card" }, h("h3", null, "The firmware station ", verdict(st.pass ? "pass" : "fail")),
          h("dl", { class: "kv" }, h("dt", { text: "Ready in" }), h("dd", { text: fmt(st.ready_ms) + " ms" }), h("dt", { text: "Waits" }), h("dd", { text: fmt(st.waits_s) + " s before it feeds the mains" }),
            h("dt", { text: "Longest tick" }), h("dd", { text: fmt(st.longest_tick_us) + " µs over " + fmt(st.ticks, 0) + " ticks, " + fmt(st.ticks_unlike_the_code_beside, 0) + " unlike the proved code" }),
            h("dt", { text: "Unlocked chips" }), h("dd", { text: fmt(st.unlocked_chips_that_feed, 0) + " of " + fmt(st.unlocked_chips_tried, 0) + " feed" }),
            h("dt", { text: "Profile changes" }), h("dd", { text: fmt(st.profile_changes_that_took, 0) + " of " + fmt(st.profile_changes_tried, 0) + " took" })))),
      h("div", { class: "card" }, h("h3", { text: "Faults put into the program, and how soon it let go" }),
        h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Fault" }), h("th", { class: "num", text: "Drivers off" }), h("th", { class: "num", text: "Coils off" }), h("th", { class: "num", text: "A switch on" }))),
          h("tbody", null, (st.harms || []).map((x) => h("tr", null, h("td", { text: x.what }), h("td", { class: "num", text: fmt(x.off_in_ms, 3) + " ms" }), h("td", { class: "num", text: fmt(x.coils_off_in_ms, 3) + " ms" }), h("td", { class: "num", text: fmt(x.switch_on_us, 1) + " µs" }))))))),
      h("div", { class: "card" }, h("h3", { text: "Stacks" }), h("p", { class: "small", text: (st.stacks || []).map((x) => x.of + " " + x.used + " of " + x.size + " bytes").join(" · ") })),
      h("div", { class: "card" }, h("h3", null, "The trip station under " + ((B.run.profiles || [])[0] || "the default profile") + " ", verdict(trip.pass ? "pass" : "fail")),
        h("p", { class: "small", text: "Longest island " + fmt(trip.longest_ms) + " ms of " + fmt(trip.limit_ms) + "; the chip ran " + fmt((trip.chip || {}).ticks, 0) + " ticks, " + fmt((trip.chip || {}).late, 0) + " late." }),
        h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Cases" }), h("th", { class: "num", text: "Runs" }), h("th", { class: "num", text: "Wrong" }), h("th", { class: "num", text: "Longest" }), h("th", { class: "num", text: "Mean" }))),
          h("tbody", null, (trip.groups || []).map((g) => h("tr", { class: g.wrong ? "bad" : "" }, h("td", { text: g.name }), h("td", { class: "num", text: fmt(g.runs, 0) }), h("td", { class: "num", text: fmt(g.wrong, 0) }), h("td", { class: "num", text: fmt(g.longest_ms) + " ms" }), h("td", { class: "num", text: fmt(g.mean_ms) + " ms" })))))))];
  });

  section("simulation", "Simulation", function () {
    const traces = (B.firmware || {}).traces || [];
    const pairs = [];
    for (let i = 0; i + 1 < traces.length; i += 2) pairs.push([traces[i], traces[i + 1]]);
    const circuit = (B.simulation || {}).circuit || [];
    const lived = (t) => { const m = /lived ([0-9.]+) ms/.exec((t.about || {}).said || ""); return m ? +m[1] : null; };
    return [h("p", { class: "lead", text: "The twin opens the mains switch on the worst island it found and records the line, the current and the frequency the program sees, once on the proved control code and once on the chip running the firmware's bytes. 0 ms is when the switch opened; each dashed line is when that run let go." }),
      pairs.map((p) => {
        const a = p[0], b = p[1];
        const marks = [{ x: 0, label: "switch opens" }];
        if (lived(a) !== null) marks.push({ x: lived(a), label: "code lets go" });
        if (lived(b) !== null) marks.push({ x: lived(b), label: "chip lets go" });
        const sa = { name: "control code", points: column(a.trace, "volts") }, sb = { name: "chip", points: column(b.trace, "volts") };
        const ha = { name: "control code", points: column(a.trace, "hertz") }, hb = { name: "chip", points: column(b.trace, "hertz") };
        const ia = { name: "control code", points: column(a.trace, "amperes") }, ib = { name: "chip", points: column(b.trace, "amperes") };
        return h("div", { class: "card" }, h("h3", { text: (a.about || {}).name ? String(a.about.name).replace(", on the proved control code", "") : "A trace" }),
          h("p", { class: "small muted", text: ((a.about || {}).said || "") + "; " + ((b.about || {}).said || "") + ". Profile " + ((a.about || {}).profile || "") + "." }),
          h("div", null, ((a.about || {}).on || []).map(onChip)),
          chart([sa, sb], { label: "Volts on the line against milliseconds", unit: "volts against ms", marks: marks }),
          chart([ia, ib], { label: "Amperes against milliseconds", unit: "amperes against ms", marks: marks }),
          chart([ha, hb], { label: "Hertz the program measures against milliseconds", unit: "hertz the program reads, against ms", marks: marks }),
          h("p", { class: "note", text: "Rows kept: " + a.trace.rows.length + " of " + a.trace.rows_in_window + " in the window (" + a.trace.rows_in_file + " in the file). Made by: " + ((a.about || {}).made_by || "") }));
      }),
      h("div", { class: "card" }, h("h3", { text: "ngspice: do the real part values do what the stations took as given?" }),
        h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Run" }), h("th", { text: "Holds" }), h("th", { text: "It says" }))),
          h("tbody", null, circuit.map((r) => h("tr", { class: r.holds === false ? "bad" : "" }, h("td", { text: r.name }), h("td", { text: r.holds === true ? "yes" : r.holds === false ? "no" : "" }), h("td", { class: "small", text: r.says || "" })))))))];
  });

  section("stamp", "Stamp", function () {
    const st = B.stamp || {};
    return [h("p", { class: "lead", text: "Every file this page was made from, by its sha256. The same files make the same page, byte for byte: runview_cli --check says whether they still do." }),
      h("div", { class: "card" }, h("dl", { class: "kv" },
        h("dt", { text: "Run" }), h("dd", { text: B.run.id }), h("dt", { text: "Asked by" }), h("dd", { text: (B.run.asked_by || {}).who + ", " + (B.run.asked_by || {}).when }),
        h("dt", { text: "Specification" }), h("dd", { text: st.specification || "" }), h("dt", { text: "Limits" }), h("dd", { text: st.limits || "" }), h("dt", { text: "Rows" }), h("dd", { text: st.tests || "" }),
        st.commit ? h("dt", { text: "Commit" }) : null, st.commit ? h("dd", { text: st.commit }) : null,
        h("dt", { text: "Note" }), h("dd", { text: B.run.note || "" }),
        B.run.rerun ? h("dt", { text: "Rerun" }) : null,
        B.run.rerun ? h("dd", null, "runview_cli run at commit " + B.run.rerun.commit + (B.run.rerun.quick ? ", quick" : ", full") + (B.run.rerun.clean === false || (B.run.rerun.clean === undefined && !B.run.rerun.key) ? ", from a tree with changes not committed" : "") + ". " + (B.run.rerun.said || ""),
          h("div", { class: "small muted", text: (B.run.rerun.steps || []).map((x) => x.name + " " + fmt(x.seconds, 0) + " s" + (x.code !== "0" && x.code !== 0 ? " (code " + x.code + ")" : "") + (x.commit && x.commit !== B.run.rerun.commit ? " at " + x.commit : "")).join(" · ") })) : null,
        (B.missing || []).length ? h("dt", { text: "Missing" }) : null, (B.missing || []).length ? h("dd", { text: B.missing.join(", ") }) : null)),
      h("div", { class: "wide" }, h("table", null, h("thead", null, h("tr", null, h("th", { text: "Role" }), h("th", { text: "File" }), h("th", { text: "sha256" }), h("th", { class: "num", text: "Bytes" }))),
        h("tbody", null, (st.inputs || []).map((i) => h("tr", null, h("td", { text: i.role + (i.path.indexOf("runs/" + B.run.id + "/") === 0 ? " · made by this run" : "") }), h("td", { class: "small", text: i.path }), h("td", { class: "small", text: short(i.sha256) }), h("td", { class: "num", text: fmt(i.bytes, 0) })))))),
      st.proved ? h("div", { class: "card", style: "margin-top:12px" }, h("h3", { text: "How far each grader is proved" }), h("dl", { class: "kv" }, Object.keys(st.proved).map((k) => [h("dt", { class: "small", text: k }), h("dd", { class: "small", text: st.proved[k] })]))) : null];
  });

  // ---- page
  document.getElementById("title").textContent = "One run: " + (B.run.device || "") ;
  const rr = B.run.rerun;
  document.getElementById("subtitle").textContent = B.run.id + " · " + (rr ? "rerun at " + rr.commit + (rr.quick ? ", quick" : "") : "kept results") + " · twin results, not measurements";
  for (const sec of SECTIONS) {
    nav.appendChild(h("a", { href: "#" + sec.id, text: sec.title }));
    const el = h("section", { id: sec.id }, h("h2", { text: sec.title }));
    try { add(el, sec.build()); } catch (e) { add(el, h("p", { class: "muted", text: "This part could not be drawn: " + e.message })); }
    main.appendChild(el);
  }
  const links = nav.querySelectorAll("a");
  const seen = new IntersectionObserver(function (es) {
    for (const e of es) if (e.isIntersecting) for (const a of links) a.setAttribute("aria-current", a.getAttribute("href") === "#" + e.target.id ? "true" : "false");
  }, { rootMargin: "-130px 0px -60% 0px" });
  for (const sec of main.querySelectorAll("section")) seen.observe(sec);
  document.getElementById("theme").addEventListener("click", function () {
    const root = document.documentElement;
    const dark = root.getAttribute("data-theme") ? root.getAttribute("data-theme") === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
    root.setAttribute("data-theme", dark ? "light" : "dark");
  });
})();
