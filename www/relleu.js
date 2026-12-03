/* Relleu 3D de les fitxes: amb el ratolí a sobre, la fitxa s'aixeca i s'inclina cap al punter.
 * Només amb ratolí (al mòbil no hi ha «a sobre») i si el sistema no demana menys moviment. */
'use strict';
(function () {
  if (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const MAX_X = 5, MAX_Y = 7;   // graus
  let actual = null;
  function deixa(el) {
    if (!el) return;
    el.classList.remove('aixecada');
    el.style.removeProperty('--rx'); el.style.removeProperty('--ry');
    el.style.removeProperty('--lx'); el.style.removeProperty('--ly');
  }
  document.addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse') return;
    const el = e.target.closest && e.target.closest('.peca:not(.buida)');
    if (el !== actual) { deixa(actual); actual = el; }
    if (!el) return;
    const r = el.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    const y = Math.min(1, Math.max(0, (e.clientY - r.top) / r.height));
    el.classList.add('aixecada');
    el.style.setProperty('--rx', ((0.5 - y) * 2 * MAX_X).toFixed(2) + 'deg');
    el.style.setProperty('--ry', ((x - 0.5) * 2 * MAX_Y).toFixed(2) + 'deg');
    el.style.setProperty('--lx', (x * 100).toFixed(0) + '%');
    el.style.setProperty('--ly', (y * 100).toFixed(0) + '%');
  }, { passive: true });
  document.addEventListener('pointerleave', () => { deixa(actual); actual = null; });
  window.addEventListener('blur', () => { deixa(actual); actual = null; });
})();
