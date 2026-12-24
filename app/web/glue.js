// Browser services for app/src/web.rs: files, saved memory and background workers.

const CLOSE = 4 << 28;
const RING = 4096;
const HIDDEN = RING + 1;

let database;
function files() {
  database ??= new Promise((done, fail) => {
    const request = indexedDB.open('super-calculator', 1);
    request.onupgradeneeded = () => request.result.createObjectStore('files');
    request.onsuccess = () => done(request.result);
    request.onerror = () => fail(request.error);
  });
  return database;
}

async function run(mode, action) {
  const table = (await files()).transaction('files', mode).objectStore('files');
  return new Promise((done, fail) => {
    const request = action(table);
    request.onsuccess = () => done(request.result);
    request.onerror = () => fail(request.error);
  });
}

// Writes happen one after another, and reads wait for them.
let writes = Promise.resolve();
function write(action) {
  writes = writes.then(() => run('readwrite', action)).catch((e) => console.error('Could not save', e));
}

/** Calculators that are closed but still saving, by file name. */
const ending = new Map();

export function store(name, bytes) {
  const copy = bytes.slice();
  write((files) => files.put(copy, name));
}

export function erase(name) {
  write((files) => files.delete(name));
}

export async function stored(name) {
  await ending.get(name);
  await writes;
  return run('readonly', (files) => files.get(name)).catch(() => undefined);
}

/** Everything but calculator memory, as [name, bytes, name, bytes, ...]. */
export async function settings() {
  try {
    const names = (await run('readonly', (files) => files.getAllKeys())).filter((n) => !n.startsWith('memory/'));
    const bytes = await Promise.all(names.map((n) => run('readonly', (files) => files.get(n))));
    return names.flatMap((n, i) => [n, bytes[i]]);
  } catch {
    return [];
  }
}

export async function download(path) {
  let response;
  try {
    response = await fetch('/' + path);
  } catch {
    throw 'Could not load the calculator. Check the connection, or reload the page to sign in again.';
  }
  if (!response.ok) throw `Could not load ${path} (${response.status}).`;
  const parts = [];
  received = 0;
  expected = Number(response.headers.get('content-length')) || 0;
  for (const reader = response.body.getReader(); ; ) {
    const { done, value } = await reader.read();
    if (done) break;
    parts.push(value);
    received += value.length;
  }
  return new Uint8Array(await new Blob(parts).arrayBuffer());
}

let received = 0;
let expected = 0;

/** The share of the newest download that has arrived, or -1 when its size is unknown. */
export function downloaded() {
  return expected ? Math.min(received / expected, 1) : -1;
}

/** The space for windows on this screen. */
export function room() {
  return new Float32Array([screen.availWidth, screen.availHeight]);
}

/**
 * One tab or window per calculator: the name finds one that is already open.
 * With a size it is a window of its own, in the middle of the screen.
 */
export function show_tab(address, width, height) {
  const left = Math.round((screen.availLeft ?? 0) + (screen.availWidth - width) / 2);
  const top = Math.round((screen.availTop ?? 0) + Math.max(screen.availHeight - height - 60, 0) / 2);
  const place = `popup,width=${Math.round(width)},height=${Math.round(height)},left=${left},top=${top}`;
  // Without an address, an open one is found but not loaded again.
  const tab = window.open('', address, width ? place : undefined);
  if (tab?.location.href === 'about:blank') tab.location = address;
  tab?.focus();
  return !!tab;
}

/** Browsers only do this in a window that the page opened. */
export function resize(width, height) {
  window.resizeTo(width + outerWidth - innerWidth, height + outerHeight - innerHeight);
}

export function this_tab() {
  return location.pathname + location.search;
}

/** Calls back when the page may be about to go away. */
export function leaving(save) {
  let lost = false;
  const reload = () => writes.then(() => location.reload());
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) save();
    else if (lost) reload();
  });
  addEventListener('pagehide', () => save());
  // Phones drop the graphics of hidden tabs, and the app cannot draw again after that.
  // A new page continues from the saved memory.
  document.getElementById('app').addEventListener('webglcontextlost', () => {
    lost = true;
    if (document.hidden) return;
    // Right after a start it would only happen again.
    if (performance.now() < 5000) {
      document.body.textContent = 'The browser stopped the graphics. Reload the page to continue.';
      return;
    }
    save();
    // Workers need a moment to hand over their memory.
    setTimeout(reload, 1000);
  });
}

// The version page is a step in the browser's history, so that Back leaves it and not the site.
// A reloaded page also starts there.
let moved = true;

export function on_move(callback) {
  addEventListener('popstate', () => {
    moved = true;
    callback();
  });
}

/** Whether the user went back or forward since the last call. */
export function has_moved() {
  const result = moved;
  moved = false;
  return result;
}

/** The model whose versions the current step shows, or -1. */
export function step() {
  return history.state?.versions ?? -1;
}

export function set_step(versions) {
  if (versions < 0) history.back();
  else if (step() < 0) history.pushState({ versions }, '');
  else history.replaceState({ versions }, '');
}

/** The page's side of a calculator that runs in a worker. */
export class Calculator {
  constructor(index, name, guest, saved, report) {
    if (!globalThis.crossOriginIsolated) throw 'This browser cannot run this calculator in the background.';
    this.name = name;
    this.report = report;
    this.ring = new Int32Array(new SharedArrayBuffer(4 * (RING + 2)));
    this.worker = new Worker('/worker.js', { type: 'module' });
    this.worker.onmessage = ({ data: [kind, data, a, b, flag] }) => {
      if (kind === 3) store(name, data);
      if (kind === 4) this.end();
      else this.report?.(kind, data, a, b, flag);
    };
    this.worker.onerror = (e) => this.report?.(2, e.message || 'The calculator stopped.', 0, 0, 0);
    this.worker.postMessage([index, guest, saved, this.ring]);
    this.seen = () => {
      Atomics.store(this.ring, HIDDEN, Number(document.hidden));
      Atomics.notify(this.ring, 0);
    };
    document.addEventListener('visibilitychange', this.seen);
    this.seen();
  }
  send(input) {
    const at = Atomics.load(this.ring, 0);
    Atomics.store(this.ring, 1 + (at & (RING - 1)), input);
    Atomics.store(this.ring, 0, (at + 1) | 0);
    Atomics.notify(this.ring, 0);
  }
  /** Let it save. After five seconds the last saved state stays as it is. */
  close() {
    this.report = undefined;
    ending.set(this.name, new Promise((done) => (this.done = done)));
    this.send(CLOSE);
    setTimeout(() => this.end(), 5500);
  }
  end() {
    this.worker.terminate();
    document.removeEventListener('visibilitychange', this.seen);
    this.report = undefined;
    if (this.done) {
      ending.delete(this.name);
      this.done();
      this.done = undefined;
    }
  }
}

// The worker's side.
let ring;
let read = 0;

export function connect(shared) {
  ring = shared;
}

/** The next input, or -1 after `ms` without one. */
export function receive(ms) {
  // Hidden calculators nearly stop, because browsers end tabs that stay busy.
  if (ms > 0 && Atomics.load(ring, HIDDEN)) ms = Math.max(ms, 250);
  if (Atomics.load(ring, 0) === read) Atomics.wait(ring, 0, read, ms);
  if (Atomics.load(ring, 0) === read) return -1;
  const input = Atomics.load(ring, 1 + (read & (RING - 1)));
  read = (read + 1) | 0;
  return input;
}

export function post(kind, data, a, b, flag) {
  self.postMessage([kind, data, a, b, flag], data instanceof Uint8Array ? [data.buffer] : []);
}
