/* Kanz counter widget - additive, fail-safe.
   Shows a small line with real numbers from the counter Worker; if the Worker is
   unreachable or returns no numbers, the line never appears and nothing else changes. */
/* load the site's language layer on pages that only include this file (generated app pages) */
(function () {
  try {
    if (window.__kanzI18n || document.getElementById('kanz-i18n')) return;
    var s = document.currentScript, all = document.getElementsByTagName('script'), i;
    if (!s || !s.src) { for (i = all.length - 1; i >= 0; i--) { if (/counter\.js/.test(all[i].src)) { s = all[i]; break; } } }
    if (!s || !s.src) return;
    var e = document.createElement('script');
    e.id = 'kanz-i18n';
    e.src = s.src.replace(/counter\.js(\?.*)?$/, 'i18n.js');
    document.head.appendChild(e);
  } catch (e) {}
})();

(function () {
  var BASE = window.KANZ_COUNTER_BASE || 'https://kanz-counter.ly5301679.workers.dev';
  var bar = null, timer = null;

  function cid() {
    try {
      var k = 'kanz_cid', v = localStorage.getItem(k);
      if (!v) { v = 'c' + Math.random().toString(36).slice(2) + Date.now().toString(36); localStorage.setItem(k, v); }
      return v;
    } catch (e) { return ''; }
  }

  function get(path, ms) {
    var ctl = ('AbortController' in window) ? new AbortController() : null;
    var t = setTimeout(function () { if (ctl) ctl.abort(); }, ms || 2500);
    return fetch(BASE + path, ctl ? {signal: ctl.signal, cache: 'no-store'} : {cache: 'no-store'})
      .then(function (r) { clearTimeout(t); if (!r.ok) throw new Error('http ' + r.status); return r.json(); })
      .catch(function (e) { clearTimeout(t); throw e; });
  }

  function fmt(n) { return (n || 0).toLocaleString('en-US'); }

  function paint(st) {
    var parts = [];
    if (st && typeof st.store === 'number' && st.store > 0) parts.push('⬇ ' + fmt(st.store) + ' تحميل');
    if (st && typeof st.online === 'number' && st.online > 0) parts.push('🟢 ' + fmt(st.online) + ' متواجد الآن');
    if (!parts.length) { hide(); return; }
    if (!bar) {
      bar = document.createElement('div');
      bar.id = 'kanz-counter';
      bar.setAttribute('dir', 'rtl');
      bar.style.cssText = 'position:fixed;top:0;left:0;right:0;z-index:2147483000;text-align:center;' +
        'font:12px/1.6 system-ui,Tahoma,sans-serif;color:#fff;background:rgba(46,31,158,.92);' +
        'padding:2px 8px;pointer-events:none;';
      document.body.appendChild(bar);
      document.body.style.paddingTop = (parseInt(getComputedStyle(document.body).paddingTop, 10) || 0) + 24 + 'px';
    }
    bar.textContent = parts.join(' • ');
  }

  function hide() { if (bar) { bar.parentNode && bar.parentNode.removeChild(bar); bar = null; } }

  function refresh() {
    // one retry: the first request to a cold worker can be slow on a fresh connection
    get('/stats', 6000).then(paint).catch(function () {
      setTimeout(function () { get('/stats', 6000).then(paint).catch(hide); }, 1500);
    });
  }

  function ping() {
    var c = cid();
    if (!c) return;
    get('/ping?cid=' + encodeURIComponent(c), 8000).then(function () { setTimeout(refresh, 800); }).catch(function () {});
  }

  function countDownload(kind, id) {
    var c = cid();
    var q = '/hit?t=' + kind + (id ? '&id=' + encodeURIComponent(id) : '') + (c ? '&cid=' + encodeURIComponent(c) : '');
    // keepalive fetch survives the navigation to the APK; sendBeacon is only the fallback
    try {
      fetch(BASE + q, {method: 'POST', cache: 'no-store', keepalive: true}).catch(function () { try { if (navigator.sendBeacon) navigator.sendBeacon(BASE + q); } catch (e) {} });
    } catch (e) {
      try { if (navigator.sendBeacon) navigator.sendBeacon(BASE + q); } catch (e2) {}
    }
  }

  function wire() {
    document.addEventListener('click', function (ev) {
      var a = ev.target && ev.target.closest ? ev.target.closest('a[href]') : null;
      if (!a) return;
      var href = a.getAttribute('href') || '';
      if (/kanz\.apk(\?|$)/.test(href)) countDownload('store');
      var holder = a.closest ? a.closest('[data-kanz-app]') : null;
      if (holder) countDownload('app', holder.getAttribute('data-kanz-app'));
    }, true);
  }

  function appLine() {
    var el = document.querySelector('[data-kanz-app]');
    if (!el) return;
    var id = el.getAttribute('data-kanz-app');
    if (!id) return;
    get('/stats?app=' + encodeURIComponent(id), 6000).then(function (st) {
      if (!st || typeof st.app !== 'number' || st.app <= 0) return;
      if (document.getElementById('kanz-appcount')) return;
      var d = document.createElement('div');
      d.id = 'kanz-appcount';
      d.setAttribute('dir', 'rtl');
      d.style.cssText = 'margin:10px auto 0;text-align:center;font:13px/1.7 system-ui,Tahoma,sans-serif;color:#4f46e5;';
      d.textContent = '⬇ ' + fmt(st.app) + ' تحميل';
      el.parentNode.insertBefore(d, el.nextSibling);
    }).catch(function () {});
  }

  function start() {
    wire();
    appLine();
    ping();
    refresh();
    timer = setInterval(refresh, 60000);
    document.addEventListener('visibilitychange', function () { if (!document.hidden) refresh(); });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();
