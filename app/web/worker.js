import init, { run_calculator } from './app.js';

onmessage = async ({ data: [index, guest, saved, ring] }) => {
  try {
    await init();
    run_calculator(index, guest, saved, ring);
  } catch (e) {
    postMessage([2, String(e?.message ?? e), 0, 0, 0]);
  }
  postMessage([4]);
};
