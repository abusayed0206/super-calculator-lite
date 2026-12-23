const $ = (id) => document.getElementById(id);
const still = matchMedia('(prefers-reduced-motion: reduce)');
const press = (key) => key.parentElement.querySelectorAll('.key').forEach((k) => k.setAttribute('aria-pressed', k === key));

// Demo clips play only while they are on screen, and never for people who asked for less motion.
const seen = new IntersectionObserver((entries) => entries.forEach(({ target, isIntersecting }) => {
  target.onScreen = isIntersecting;
  if (isIntersecting && !still.matches) target.play().catch(() => {}); else target.pause();
}), { threshold: 0.25 });
const model = $('model');
[model, ...document.querySelectorAll('video[data-lazy]')].forEach((v) => {
  if (still.matches) v.controls = true;
  seen.observe(v);
});

document.querySelectorAll('[data-id]').forEach((key) => key.addEventListener('click', () => {
  const { id, size, shape, name, does } = key.dataset;
  press(key);
  [model.width, model.height] = size.split(' ');
  model.className = 'm-' + shape;
  model.poster = `/video/${id}.webp`;
  model.src = `/video/${id}.mp4`;
  if (!still.matches) model.play().catch(() => {});
  $('model-name').textContent = name;
  $('model-does').textContent = does;
}));

document.querySelectorAll('[data-count]').forEach((key) => key.addEventListener('click', () => {
  press(key);
  $('count').textContent = key.dataset.count;
  $('count-label').textContent = key.dataset.label;
}));

// The film has a portrait and a landscape cut. The browser picks once, so pick again when the screen turns.
const promo = $('promo');
const play = $('play');
play.hidden = false;
play.addEventListener('click', () => { promo.play(); promo.focus(); });
promo.addEventListener('play', () => { play.hidden = true; });
const upright = matchMedia('(orientation: portrait)');
const cut = () => {
  promo.poster = `/video/promo-${upright.matches ? 'portrait' : 'landscape'}.webp`;
};
cut();
upright.addEventListener('change', () => {
  cut();
  if (promo.paused && !promo.currentTime) promo.load();
});
