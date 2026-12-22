// What a part is, from the scene: its order, its place in the circuit, and the chip's pins that its nets reach.
const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));

export function about(scene, device, name) {
  const close = '<button class="close" type="button">Close</button>', part = scene.parts[name], thing = scene.things?.[name];
  if (!part) return thing ? `${close}<h2>${esc(name)}</h2><p>${esc(thing.what)}</p>` : '';
  const hero = scene.parts[scene.hero], roles = hero.roles || {};
  const block = scene.blocks.find(b => b.parts.includes(name));
  const nets = [...new Set(Object.values(part.pins || {}).filter(Boolean))];
  const on = Object.entries(hero.pins).filter(([, n]) => n && nets.includes(n) && (roles[n] !== 'power_in'));
  const driven = device.lines.filter(l => l.switched.some(([p]) => p === name) || (l.lamp && name === scene.lamp));
  const what = { output: 'the program sets it', input: 'the program reads it' };
  const pins = name === scene.hero ? [] : on.filter(([p]) => what[roles[p]]);
  return `${close}<h2>${esc(name)}</h2><p><b>${esc(part.maker)} ${esc(part.number)}</b> ${esc(part.value)} <span class="muted">${esc(part.type)}</span></p>
    ${block ? `<p>${esc(block.name)}. ${esc(block.does)}</p>` : ''}
    ${pins.length ? `<p>On the chip: ${pins.map(([p, n]) => `${esc(p)}, net ${esc(n)} (${what[roles[p]]})`).join('; ')}.</p>` : ''}
    ${driven.length ? `<p>The program works it from ${driven.map(l => esc(l.pin)).join(' and ')}.</p>` : ''}
    <p class="muted">Nets: ${nets.map(esc).join(', ')}</p>`;
}
