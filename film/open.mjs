// Opens a viewer's folder in a headless browser under a made-up host, so that no port is opened.
import { createRequire } from 'node:module';
import { existsSync, readFileSync } from 'node:fs';
import { join, extname } from 'node:path';

const types = { '.html': 'text/html', '.js': 'text/javascript', '.json': 'application/json', '.glb': 'model/gltf-binary', '.ttf': 'font/ttf', '.csv': 'text/csv', '.svg': 'image/svg+xml' };
const need = createRequire(import.meta.url);

/** Playwright, from PLAYWRIGHT if that names its folder. */
export function playwright() {
  try { return need(process.env.PLAYWRIGHT || 'playwright'); } catch { console.error('Playwright is not here. Set PLAYWRIGHT to its folder.'); process.exit(2); }
}

/** `own` keeps to the laptop's own graphics; without it the browser is asked for the NVIDIA card, where there is one. */
export function launch(own = false) {
  const card = '/usr/share/glvnd/egl_vendor.d/10_nvidia.json';
  if (own || !existsSync(card)) return playwright().chromium.launch({ args: ['--use-angle=gl', '--enable-gpu', '--ignore-gpu-blocklist'] });
  const env = { ...process.env, __NV_PRIME_RENDER_OFFLOAD: '1', __GLX_VENDOR_LIBRARY_NAME: 'nvidia', __EGL_VENDOR_LIBRARY_FILENAMES: card };
  return playwright().chromium.launch({ env, args: ['--use-gl=angle', '--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] });
}

/** Serves `folder` to the page. `posted(path, bytes)` gets what the page sends back; `fetched(path, bytes)` what it reads. */
export async function serve(page, folder, { posted, fetched } = {}) {
  await page.route('http://film.test/**', route => {
    const at = decodeURIComponent(new URL(route.request().url()).pathname);
    if (route.request().method() === 'POST') { posted?.(at, route.request().postDataBuffer()); return route.fulfill({ status: 200, body: '' }); }
    const path = join(folder, at);
    if (!existsSync(path)) return route.fulfill({ status: 404, body: '' });
    const body = readFileSync(path);
    fetched?.(at, body.length);
    route.fulfill({ status: 200, contentType: types[extname(path)] || 'application/octet-stream', body });
  });
}
