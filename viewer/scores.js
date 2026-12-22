// The scores: each design beside the reference, how far the twin's word goes, the requirements, and what the device is made of.
// It works nothing out but sums for show. Every figure comes from scorecard.json and materials.json.
function Scores({ M, el, icon, num, withUnit, percent, several, stationName, verdict, openStation, root, strip }) {
  const S = M.scores, W = M.materials, PAGES = [];
  const two = v => v.toFixed(2), whole = v => v > 0 && v < .005 ? "under 1 %" : Math.round(v * 100) + " %";
  const ranked = (rows, key) => Object.entries(rows).sort((a, b) => b[1][key] - a[1][key]);
  const link = (url, text) => url ? el("a", { href: url, target: "_blank", rel: "noopener" }, text) : text;
  const grams = g => g >= 100 ? Math.round(g).toLocaleString("en") + " g" : g >= 1 ? g.toFixed(1) + " g" : g >= .001 ? Number((g * 1000).toPrecision(2)) + " mg" : "under 1 mg";
  const heap = g => g >= 1e6 ? Number((g / 1e6).toPrecision(2)).toLocaleString("en") + " t" : g >= 1e3 ? Number((g / 1e3).toPrecision(2)).toLocaleString("en") + " kg" : g >= 1 ? Number(g.toPrecision(2)) + " g" : Number((g * 1e3).toPrecision(2)) + " mg";
  const MARK = { K: "known", E: "worked out", "?": "a guess" };
  const bar = (share, hard) => { const u = el("u", { class: hard ? "hard" : "" }); u.style.width = Math.max(0, Math.min(1, share)) * 100 + "%"; return el("i", { class: "track" }, u); };
  const fig = f => el("p", { class: "line" + (f.holds === false ? " past" : "") }, el("span", {}, `${f.on.map(o => o.replace(/^\w+:/, "")).join(", ")}: ${f.what}`), el("b", {}, f.limit === null ? withUnit(f.value, f.unit) : f.sense === "at least" ? `${withUnit(f.value, f.unit)}, at least ${num(f.limit)}` : `${num(f.value)} of ${withUnit(f.limit, f.unit)}`));
  // since version 2 of the Bench only the safety rows of the list of functions are in the score; version 1 had them all
  const factor = d => d.safety === undefined ? d.completeness : d.safety;
  const title = d => d.name + (d.round ? `, answer ${d.round}` : "");

  if (S) {
    const best = S.designs.filter(d => d.ranked), most = Math.max(...best.map(d => d.score)), T = S.trust.newest;
    const doubt = `The twin let ${T.missed} of the ${T.faults} newest planted faults through, and refused ${T.refused} of ${T.sound} sound designs.`;
    const card = d => {
      const bad = d.gates.filter(g => g.verdict === "fail"), idle = d.gates.filter(g => g.verdict === "not run"), musts = d.missing.filter(m => m.must);
      const why = d.ranked ? `All ${d.gates.length} stations pass` + (d.safety === undefined ? `, and ${whole(d.completeness)} of the needed functions are there` : "")
        : [bad.length ? `${several(bad.length, "station fails", "stations fail")}: ${bad.map(g => g.station).join(", ")}` : "", idle.length ? `${idle.length} not run` : "", musts.length ? `${several(musts.length, "must is", "musts are")} missing` : ""].filter(Boolean).join(". ");
      const gate = g => el("details", { class: "gate" }, el("summary", {}, el("span", { class: "gname" }, stationName(g.station)), verdict(g.verdict)),
        el("p", { class: "says" }, g.says), ...g.broken.map(fig), g.more_broken ? el("p", { class: "hint" }, `And ${g.more_broken} more.`) : null, g.nearest.length ? el("p", { class: "hint" }, "Closest to a limit, of what holds:") : null, ...g.nearest.map(fig));
      return el("article", { class: "station score" },
        el("header", {}, el("h3", {}, title(d)), el("b", { class: "big" + (d.ranked ? "" : " zero") }, d.ranked ? two(d.score) : "0")),
        d.ranked ? bar(d.score / most) : null, el("p", { class: "says" }, why + "."),
        el("details", {}, el("summary", {}, "Where this number comes from"),
          d.missing.length ? el("div", {}, el("h4", {}, "What is missing"), ...d.missing.map(m => el("p", { class: "line" + (m.must ? " past" : "") }, el("span", {}, m.function), el("b", {}, m.must ? "a must" : d.safety === undefined || m.in_score ? "counts" : "told, not scored")))) : null,
          el("h4", {}, "Figures of merit, beside the reference"),
          ...d.merits.map(m => el("div", { class: "merit" },
            el("p", { class: "line" }, el("span", {}, `${m.id} ${m.name}`), el("b", {}, withUnit(m.value, m.unit))),
            el("p", { class: "hint" }, `Reference ${withUnit(m.reference, m.unit)}, less is ${m.better === "less" ? "better" : "worse"}. Ratio ${two(m.ratio)}${m.held ? ", held at the cap" : ""}, weight ${whole(m.weight)}: × ${m.adds.toFixed(3)}. From the ${m.station} ${m.station === "catalogue" ? "of parts" : "station"}.`),
            m.note ? el("p", { class: "hint" }, "The least one: " + m.note) : null)),
          el("p", { class: "sum" }, `${d.safety === undefined ? `${whole(d.completeness)} complete` : `${whole(d.safety)} left by the safety rules`} × index ${two(d.index)} = ${two(factor(d) * d.index)}${d.ranked ? "" : ", and 0 since it isn't allowed to be ranked"}.`),
          d.class_spec ? el("div", {}, el("h4", {}, "The class specification's figures"),
            el("p", { class: "hint" }, `The Specification is the gate: ${d.class_spec.gate.passed ? "it passes" : "it fails, so it has no rank"}. Then the class's twelve figures of merit, each beside the best design so far as well as the reference.`),
            ...d.class_spec.merits.map(m => el("p", { class: "line" + (m.graded ? "" : " quiet") }, el("span", {}, `${m.id} ${m.name}`), el("b", {}, m.graded ? (m.vs_best === null || m.vs_best === undefined ? "graded" : `${two(m.vs_best)} of the best`) : m.value !== null && m.value !== undefined ? `${m.value} ${m.unit}, weight 0` : "not graded"))),
            el("p", { class: "hint" }, d.class_spec.merits.filter(m => !m.graded).map(m => `${m.id}: ${m.how.replace(/^[^:]*: /, "")}`).join(" ")),
            d.class_spec.index_best !== null ? el("p", { class: "sum" }, `Index against the best so far: ${two(d.class_spec.index_best)}. It is 1 only for a design that is best on every figure.`) : null,
            el("p", { class: "hint" }, `Graded against ${d.class_spec.specification}. Stamp ${d.stamp}. A diagnostic, not a target.`)) : null,
          el("h4", {}, "Its stations"), ...d.gates.map(gate), el("p", { class: "hint" }, `The run: ${d.file}${d.usd ? `. Its answers cost US$${two(d.usd)}` : ""}.`)));
    };
    PAGES.push(["designs", "Designs", () => {
      const steady = Object.entries(S.first_under_any_weights).sort((a, b) => b[1] - a[1])[0], top = best[0];
      return [el("h2", {}, `${top.name} leads with ${two(top.score)}`), el("p", {}, `${best.length} of ${S.designs.length} designs pass each station. PLUGS's reference is 1.00 by definition.`),
        el("div", { class: "two" }, el("div", { class: "near" }, el("h3", {}, "How a score is made"),
          el("ol", { class: "steps" },
            el("li", {}, el("b", {}, "Each station is a gate."), " One failed station, or one missing must such as a fuse, makes the score 0."),
            el("li", {}, el("b", {}, "Is it complete?"), " The share of the needed functions that have a part."),
            el("li", {}, el("b", {}, "How good is it?"), " " + top.merits.map((m, i) => `${i ? m.name.toLowerCase() : m.name} ${whole(m.weight)}`).join(", ") + ". Each is a ratio to the reference, held between a third and three."),
            el("li", {}, el("b", {}, "Score = complete × index."), " The index is the weighted geometric mean of the ratios.")),
          el("p", { class: "again" }, "How far to trust it: " + doubt + " So a pass here isn't proof, and nothing was measured on a bench."),
          el("p", { class: "hint" }, `The weights are a placeholder, and PLUGS has to set them. ${S.designs.find(d => d.id === steady[0]).name} comes first under ${steady[1] === 1 ? "each" : whole(steady[1])} of 20,000 other sets of weights too, drawn at random.`),
          el("p", { class: "hint" }, "These designs are power circuits. The control board, the program and the box were given, so no design has a score for Secure or Circular.")),
        el("div", { class: "stations" }, el("h3", {}, "The designs"), S.designs.map(card)))];
    }]);
    PAGES.push(["twin", "The twin", () => {
      const last = S.trust.sets[S.trust.sets.length - 1], caught = ranked(S.trust.stations, "caught"), peak = caught[0][1].caught, CALLED = { small: "Small, the control board", completeness: "List of needed functions", "cannot be read": "Refused before any station" };
      return [el("h2", {}, `The twin scores ${two(last.score)} on faults that it had never seen`), el("p", {}, "Another model planted faults in our own inverter, and sound changes beside them. The score is 1, less the share of faults missed, less the share of sound changes refused."),
        el("div", { class: "two" }, el("div", { class: "near" }, el("h3", {}, "Three sets, each planted anew"),
          ...S.trust.sets.map((s, k) => el("details", { class: "gate" }, el("summary", {}, el("span", { class: "gname" }, `Set ${k + 1}, by ${s.by}`), el("b", { class: "mid" }, two(s.score))),
            el("p", { class: "says" }, `${s.caught} of ${s.faults} faults caught. ${s.refused} of ${s.sound} sound changes refused.`), ...s.missed.map(m => el("p", { class: "line past" }, el("span", {}, `${m.id}: ${m.breaks}`), el("b", {}, "missed"))), el("p", { class: "hint" }, "The run: " + s.file))),
          el("p", { class: "again" }, `With so few faults, the true share missed could be anywhere from ${whole(T.missed_likely[0])} to ${whole(T.missed_likely[1])}.`),
          el("p", { class: "hint" }, "The stations were mended after each set. Now they catch all that they missed, and still refuse 2 sound changes. That isn't a score, for they were fitted to these sets. Only a new set is.")),
        el("div", { class: "near" }, el("h3", {}, "What each station caught"), el("p", { class: "hint" }, "Planted faults that a station stopped, over all three sets. A station that was never tested by a fault hasn't shown that it can fail."),
          ...caught.map(([name, r]) => el("div", { class: "merit" }, el("p", { class: "line" }, el("span", {}, CALLED[name] || stationName(name)), el("b", {}, `${r.caught}${r.alone ? `, ${r.alone} of them alone` : ""}`)), bar(r.caught / peak)))))];
    }]);
    const STATE = { checked: "Checked", broken: "Fails", designed: "Designed to", outside: "Needs a lab, a maker or a real unit", open: "Not covered" }, PART = { safe: "Safe", secure: "Secure", connected: "Connected", circular: "Circular" };
    PAGES.push(["asks", "Requirements", () => {
      const Q = S.requirements, order = Object.keys(PART).filter(p => Q.parts[p]), all = order.reduce((n, p) => n + Q.parts[p].asked, 0), held = order.reduce((n, p) => n + Q.parts[p].checked, 0);
      const state = r => r.state === "not asked" ? "none" : r.holds === false ? "broken" : r.state;
      const item = r => el("details", { class: "gate" }, el("summary", {}, el("span", { class: "gname" }, r.title, el("small", {}, [r.id, r.source.standard].filter(Boolean).join(", "))), el("span", { class: "chip " + state(r) }, STATE[state(r)] || "Not asked of it")),
        el("p", { class: "says" }, r.asks), r.how ? el("p", {}, r.how) : null,
        ...r.checks.map(c => el("button", { class: "line go" + (c.holds === false ? " past" : ""), on: () => openStation(c.station) }, el("span", {}, `${stationName(c.station)} station${c.what ? ": " + c.what : ""}`), el("b", {}, c.what ? (c.limit === null ? withUnit(c.value, c.unit) : c.sense === "at least" ? `${withUnit(c.value, c.unit)}, at least ${num(c.limit)}` : `${num(c.value)} of ${withUnit(c.limit, c.unit)}`) + (c.holds === false ? ", over" : "") : c.verdict))),
        r.to_do ? el("p", {}, el("b", {}, "To do: "), r.to_do) : null,
        el("p", { class: "hint" }, "Source: ", link(r.source.url, [r.source.standard, r.source.clause].filter(Boolean).join(", ")), r.source.read ? `. ${{ "own text": "We read its own text", secondary: "We read it second-hand", "not read": "We haven't read it", proposal: "A proposal of PLUGS" }[r.source.read]}.` : "."));
      return [el("h2", {}, `${held} of ${all} requirements are checked and hold`), el("p", {}, Q.about),
        el("div", { class: "parts4" }, order.map(p => { const c = Q.parts[p], kinds = ["checked", "designed", "outside", "open", "broken"].filter(k => c[k]);
          const row = el("div", { class: "stack", role: "img", "aria-label": kinds.map(k => `${c[k]} ${STATE[k]}`).join(", ") }, kinds.map(k => { const i = el("i", { class: k }); i.style.flexGrow = c[k]; return i; }));
          return el("button", { class: "near part", on: () => document.getElementById("asks-" + p).scrollIntoView({ block: "start" }) }, el("h3", {}, PART[p]), row, ...kinds.map(k => el("p", { class: "line" }, el("span", {}, el("i", { class: "dot " + k }), STATE[k]), el("b", {}, String(c[k]))))); })),
        ...order.map(p => el("section", { class: "near", id: "asks-" + p }, el("h3", {}, PART[p]), Q.rows.filter(r => r.part === p).sort((a, b) => ["broken", "open", "outside", "designed", "checked", "none"].indexOf(state(a)) - ["broken", "open", "outside", "designed", "checked", "none"].indexOf(state(b))).map(item)))];
    }]);
  }

  const G = S && S.stages;
  if (G) PAGES.push(["stages", "Stages", () => {
    const rows = G.stages, ran = rows.filter(r => r.verdict === "pass" || r.verdict === "fail"), CHIP = { pass: "checked", fail: "broken", "not run": "outside", "could not run": "open" };
    const figs = r => Object.entries(r.figures || {}).slice(0, 8).map(([k, v]) => el("p", { class: "line" }, el("span", {}, k), el("b", {}, typeof v === "number" ? num(v) : String(v))));
    const base = r => Object.entries(r.baselines || {}).map(([k, v]) => el("p", { class: "line" }, el("span", {}, k), el("b", {}, typeof v === "number" ? two(v) : String(v))));
    const stage = r => el("details", { class: "gate" }, el("summary", {}, el("span", { class: "gname" }, `${r.stage}. ${r.title}`, el("small", {}, r.rev || "")), el("span", { class: "chip " + (CHIP[r.verdict] || "outside") }, r.verdict + (r.score === null || r.score === undefined ? "" : ", " + two(r.score)))),
      ...figs(r), r.baselines ? el("h4", {}, "The graded answers") : null, ...base(r),
      el("p", {}, el("b", {}, "Its physical half: "), r.physical || "not named"), r.why_not_yet ? el("p", { class: "hint" }, "Why not yet: " + r.why_not_yet) : null,
      el("p", { class: "hint" }, `Parts: ${(r.parts || []).join(", ")}. Each writes one file of lines in results/stages.`));
    return [el("h2", {}, `${ran.length} of ${rows.length} stages run in the twin`),
      el("p", {}, "Five stages on the bench, for one device from its design to the day it is taken apart, and five in place, from the house to the country. Each predicts with a range what its physical half would measure, and stores the prediction with its hash before anything is measured. Rev 0 is digital only."),
      el("div", { class: "stations" }, rows.map(stage)),
      el("p", { class: "hint" }, `Graded against ${G.specification}. Stamp ${G.stamp}. The grades are for learning: none is a target, a reward or a ranking.`)];
  }]);
  const L = S && S.loop;
  if (L) PAGES.push(["loop", "Loop review", () => {
    const FATE = { changed: "checked", parked: "designed", dropped: "outside" }, next = (L.reviews || []).map(r => r.date).sort()[0];
    const row = f => { const p = f.fate || f.proposed || {}; return el("details", { class: "gate" }, el("summary", {}, el("span", { class: "gname" }, f.what, el("small", {}, f.source)), el("span", { class: "chip " + (FATE[p.fate] || "open") }, (f.fate ? "" : "proposed: ") + (p.fate || "none"))),
      el("p", {}, p.reason || ""), p.look_again ? el("p", { class: "hint" }, "Look again: " + p.look_again) : null, p.version ? el("p", { class: "hint" }, "Lands in: " + p.version) : null, f.to_do ? el("p", { class: "hint" }, "To do: " + f.to_do) : null); };
    return [el("h2", {}, `${L.findings.length} findings, ${L.waiting} waiting for David`),
      el("p", {}, `Each finding gets a fate within one pass of the loop: changed, with the version it lands in; parked, with a reason and a date; or dropped, with a reason. A session proposes, and David decides at the review. ${next ? "The first review is proposed for " + next + "." : ""}`),
      el("div", { class: "stations" }, L.findings.map(row))];
  }]);

  if (W) PAGES.push(["materials", "Materials", () => {
    const LIST = { canada: "Canada", usa: "USA", eu_critical: "EU critical", eu_strategic: "EU strategic" }, WHERE = { box: "Aluminium box", filling: "Silicone filling", windings: "Transformers and coils", board: "Board and its small parts", capacitors: "Large capacitors", pads: "Soft pads" };
    const places = ranked(W.places, "grams"), top = places[0][1].grams, metals = ranked(W.metals, "grams"), listed = metals.filter(([, m]) => m.lists.includes("canada"));
    const cad = v => "$" + two(v), worth = Object.fromEntries(W.worth.metals.map(r => [r.metal, r]));
    const metal = ([name, m]) => el("details", { class: "gate" }, el("summary", {}, el("span", { class: "gname" }, name.charAt(0).toUpperCase() + name.slice(1), el("small", {}, m.lists.length ? "Critical: " + m.lists.filter(l => l !== "eu_strategic" || !m.lists.includes("eu_critical")).map(l => LIST[l].replace(" critical", "")).join(", ") : "On no list")), el("b", { class: "mid" }, grams(m.grams))),
      el("p", {}, `Between ${grams(m.least)} and ${grams(m.most)}. ${Object.entries(m.marks).map(([k, g]) => `${whole(g / m.grams)} of it is ${MARK[k]}`).join(", ")}.`),
      el("p", {}, "Most of it: " + m.most_in.map(w => `${w.what} ${grams(w.grams)}`).join(", ") + "."),
      worth[name] ? el("p", {}, `Worth ${worth[name].cad < .005 ? "under a cent" : cad(worth[name].cad)} at the market price of ${worth[name].date}. ` + (worth[name].share === null ? "We found no figure for what a copper smelter gets back." : worth[name].share === 0 ? "A copper smelter gets none of it back, so only what comes off by hand has a place to go." : `A copper smelter gets about ${whole(worth[name].share)} of it back.`)) : null);
    return [el("h2", {}, `${(W.mass / 1000).toFixed(1)} kg, and ${whole(W.stream.share)} of it has a place to go`), el("p", {}, `Worked out from the device file and the copper on the board. Of the mass, ${whole(W.sure.K)} is read from a maker's document, ${whole(W.sure.E)} is worked out and ${whole(W.sure["?"])} is a guess.`),
      W.before ? el("p", { class: "again" }, W.before) : null,
      el("div", { class: "two" }, el("div", { class: "near" }, el("h3", {}, "Where the mass is"),
        ...places.map(([name, p]) => el("div", { class: "merit" }, el("p", { class: "line" }, el("span", {}, WHERE[name] || name), el("b", {}, grams(p.grams))), bar(p.grams / top, !p.stream), el("p", { class: "hint" }, p.stream ? "Goes to: " + p.stream : "Nobody takes it back as a material"))),
        el("h3", {}, "What a recycler could be paid"), el("p", { class: "hint" }, `Canadian dollars for one device, at 1 US$ = ${W.worth.rate}.`),
        ...W.worth.paid.map(p => el("div", { class: "merit" }, el("p", { class: "line" }, el("span", {}, WHERE[p.place] || p.place), el("b", {}, cad(p.cad))), el("p", { class: "hint" }, "As: ", link(p.url, p.as), `, ${p.date}.${p.reached ? "" : " Only if the box can be opened."}`))),
        el("p", { class: "sum" }, `${cad(W.worth.paid_cad)} as scrap today. The metals alone are worth ${cad(W.worth.metals_cad)} at market price.`),
        el("p", { class: "hint" }, "A place to go isn't the same as recovered: from the board, a smelter gets the copper, silver, gold and tin, and burns the rest. Nobody publishes how long it takes to take such a box apart, and that time decides whether it pays.")),
      el("div", { class: "near" }, el("h3", {}, `${listed.length} metals on Canada's critical list`), el("p", { class: "hint" }, "Tap a metal to see where it is and how sure the figure is."), ...metals.map(metal),
        el("p", { class: "hint" }, "Lists: ", ...Object.entries(W.critical).flatMap(([k, l], i) => [i ? ", " : "", link(l.url, LIST[k])]), ". A list can mean a purer grade than what is in here."),
        el("h3", {}, "From one home to a country"), el("p", { class: "hint" }, "One of these in each home. A feeder here is 1,000 homes, and the country is a million. Both counts are examples."),
        el("table", {}, el("thead", {}, el("tr", {}, ...["", "Home", "Feeder", "Country"].map(t => el("th", { scope: "col" }, t)))), el("tbody", {}, ...["aluminium", "copper", "manganese", "tin", "silver", "gold"].filter(m => W.metals[m]).map(m => el("tr", {}, el("th", { scope: "row" }, m), ...[1, 1e3, 1e6].map(n => el("td", {}, heap(W.metals[m].grams * n)))))))))];
  }]);

  const B = M.papers;
  if (B) PAGES.push(["box", "Box", () => {
    const picture = text => { const d = new DOMParser().parseFromString(text, "image/svg+xml").documentElement; d.setAttribute("role", "img"); return el("div", { class: "paper" }, document.importNode(d, true)); }, b = B.box;
    return [el("h2", {}, `${b.outside_mm.join(" × ")} mm, ${b.screws} screws, and nothing glued`),
      el("p", {}, "Drawn from the device file by papers_build, beside the label, a declaration and a repair guide. The parts in orange wear, and the guide has the way to each."),
      el("div", { class: "two" }, el("div", { class: "near" }, picture(B.drawing)),
        el("div", { class: "near" }, el("h3", {}, "The label"), picture(B.label),
          el("h3", {}, "What the papers work out"),
          el("div", { class: "merit" }, el("p", { class: "line" }, el("span", {}, "A wire inside touches the box"), el("b", {}, `${b.earth_fault_A} A`)), el("p", { class: "hint" }, `Through the earth pin. A 15 A breaker opens at once from ${b.breaker_opens_at_A} A. The resistances are typical ones.`)),
          el("div", { class: "merit" }, el("p", { class: "line" }, el("span", {}, "Recycled metal"), el("b", {}, `${Math.round(b.recycled_share * 100)} %`)), el("p", { class: "hint" }, `${b.recycled_g} g in the box, of the whole mass, if the mill's certificate says so.`)),
          el("div", { class: "merit" }, el("p", { class: "line" }, el("span", {}, "Blanks that only a maker can fill"), el("b", {}, String(b.blanks_for_a_maker))), el("p", { class: "hint" }, "Who answers a report of a weakness, how soon, until when, who takes it back, and the serial number.")))) ];
  }]);

  let now = "";
  function show(name) {
    const page = PAGES.find(p => p[0] === name) || PAGES[0];
    if (!page || page[0] === now) return;
    now = page[0];
    for (const b of strip.children) b.setAttribute("aria-current", b.dataset.page === now);
    root.replaceChildren(el("div", { class: "wide" }, page[2](), el("div", { class: "foot" }, el("p", {}, M.about), el("p", {}, `Stamp ${M.stamp.hash}${M.stamp.commit ? `, commit ${M.stamp.commit}` : ""}.`), S && S.specification ? el("p", {}, `Every score here was graded against ${S.specification}, stamp ${S.stamp.id}.`) : null)));
    root.scrollTo(0, 0);
  }
  strip.append(...PAGES.map(([id, name]) => el("button", { "data-page": id, on: () => { show(id); strip.dispatchEvent(new Event("turned")); } }, name)));
  return { show, now: () => now, pages: PAGES.map(p => p[0]) };
}
