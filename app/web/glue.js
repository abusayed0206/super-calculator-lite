// Browser services for app/src/web.rs: files, saved memory and background workers.

const CLOSE = 4 << 28;
const RING = 4096;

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
  document.addEventListener('visibilitychange', () => document.hidden && save());
  addEventListener('pagehide', () => save());
}

/** The page's side of a calculator that runs in a worker. */
export class Calculator {
  constructor(index, name, guest, saved, report) {
    if (!globalThis.crossOriginIsolated) throw 'This browser cannot run this calculator in the background.';
    this.name = name;
    this.report = report;
    this.ring = new Int32Array(new SharedArrayBuffer(4 * (RING + 1)));
    this.worker = new Worker('/worker.js', { type: 'module' });
    this.worker.onmessage = ({ data: [kind, data, a, b, flag] }) => {
      if (kind === 3) store(name, data);
      if (kind === 4) this.end();
      else this.report?.(kind, data, a, b, flag);
    };
    this.worker.onerror = (e) => this.report?.(2, e.message || 'The calculator stopped.', 0, 0, 0);
    this.worker.postMessage([index, guest, saved, this.ring]);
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
  if (Atomics.load(ring, 0) === read) Atomics.wait(ring, 0, read, ms);
  if (Atomics.load(ring, 0) === read) return -1;
  const input = Atomics.load(ring, 1 + (read & (RING - 1)));
  read = (read + 1) | 0;
  return input;
}

export function post(kind, data, a, b, flag) {
  self.postMessage([kind, data, a, b, flag], data instanceof Uint8Array ? [data.buffer] : []);
}
