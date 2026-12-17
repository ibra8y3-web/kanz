/* NAYR emblem, printed inline on Kanz app pages.
 *
 * Adds a fixed section under the download card holding the app page's NAYR
 * emblem, so it reads like a mark printed on the item instead of a popup.
 *
 * The emblem is NAYR-EMBLEM-1: concentric rings of dark data dots inside a
 * violet ring with a centre anchor, drawn by the same Rust engine the app and
 * the SDK use (nayr.js + nayr-wasm.js, same origin). It is one static image,
 * not a sequence, and there is no other code format in this file: nothing here
 * can produce the old square grid.
 *
 * The engine loads only when the section scrolls into view, and the symbol box
 * is reserved in the layout from the first paint so nothing jumps when it fills
 * in. Anything that goes wrong (asset missing, engine throws, no canvas)
 * removes the section again and leaves the rest of the page untouched.
 */
(function () {
  'use strict';

  var STYLE_ID = 'nyr-inline-style';
  var SEC_ID = 'nyr-symbol';
  var readerHref = '/nayr/';
  var SIZE = 640;           // drawn size in px; one emblem carries 108 bytes
  var URI_TYPE = 5;         // payload content type: a web address

  var CSS = [
    '.nyr-card{text-align:center}',
    '.nyr-card .nyr-h{margin:0 0 10px;font-size:15px;font-weight:bold;color:#1c1b29}',
    '.nyr-stage{width:min(260px,100%);aspect-ratio:1/1;margin:0 auto;background:#fff;',
    'border:1px solid #e6e6f0;border-radius:8px;display:flex;align-items:center;',
    'justify-content:center;overflow:hidden}',
    '.nyr-stage canvas{width:100%;height:100%;display:block;image-rendering:auto}',
    '.nyr-stage .nyr-wait{color:#8a86a8;font-size:13px}',
    '.nyr-card .nyr-cap{margin:12px 0 0;font-size:13px;color:#555;line-height:1.7}',
    '.nyr-card .nyr-cap a{color:#5b3fd4;font-weight:bold;text-decoration:none}',
    '.nyr-card .nyr-meta{margin:6px 0 0;font-size:11px;color:#999}'
  ].join('');

  function addStyle() {
    if (document.getElementById(STYLE_ID)) return;
    var s = document.createElement('style');
    s.id = STYLE_ID;
    s.textContent = CSS;
    (document.head || document.documentElement).appendChild(s);
  }

  function appName() {
    var el = document.querySelector('.card .h h1') || document.querySelector('h1');
    return el ? el.textContent.trim() : '';
  }

  function storeUrl() {
    var path = location.pathname.replace(/index\.html$/, '');
    if (path.charAt(path.length - 1) !== '/') path += '/';
    return location.origin + path;
  }

  /* The card that holds the APK download action. */
  function downloadCard() {
    var dl = document.querySelector('a.b.p') || document.querySelector('.b.p');
    return dl ? dl.closest('.card') : null;
  }

  function build() {
    var card = document.createElement('div');
    card.className = 'card nyr-card';
    card.id = SEC_ID;

    var h = document.createElement('p');
    h.className = 'nyr-h';
    h.textContent = 'رمز ناير';

    var stage = document.createElement('div');
    stage.className = 'nyr-stage';
    stage.setAttribute('aria-busy', 'true');
    var wait = document.createElement('span');
    wait.className = 'nyr-wait';
    wait.textContent = 'جارٍ التحضير…';
    stage.appendChild(wait);

    var cap = document.createElement('p');
    cap.className = 'nyr-cap';
    cap.appendChild(document.createTextNode('امسح الرمز بكاميرا '));
    var a = document.createElement('a');
    a.href = readerHref;
    a.textContent = 'تطبيق ناير';
    cap.appendChild(a);
    cap.appendChild(document.createTextNode(' لقراءة رابط التطبيق.'));

    var meta = document.createElement('p');
    meta.className = 'nyr-meta';

    card.appendChild(h);
    card.appendChild(stage);
    card.appendChild(cap);
    card.appendChild(meta);
    return { card: card, stage: stage, meta: meta };
  }

  /* The id the page itself opens with: the "افتح في كنز" link carries it. */
  function appIdLink() {
    var a = document.querySelector('a[href^="kanz://app?id="]');
    return a ? a.getAttribute('href') : '';
  }

  function fill(parts, nayr) {
    var cap = nayr.opticalCapacity(SIZE);
    var payload = storeUrl();
    var stream = nayr.opticalStream(URI_TYPE, null, new TextEncoder().encode(payload));
    if (!stream || stream.length > cap) {
      // A page address too long for one emblem carries the app id instead; the
      // Kanz app opens kanz://app?id=<id> straight onto the same page.
      var short = appIdLink();
      if (!short) throw new Error('payload too long');
      payload = short;
      stream = nayr.opticalStream(URI_TYPE, null, new TextEncoder().encode(payload));
      if (!stream || stream.length > cap) throw new Error('payload too long');
    }

    var img = nayr.opticalRenderRgb(stream, SIZE);
    if (!img || !img.width) throw new Error('no image');

    var canvas = document.createElement('canvas');
    canvas.width = img.width;
    canvas.height = img.height;
    var ctx = canvas.getContext('2d');
    var frame = ctx.createImageData(img.width, img.height);
    for (var i = 0, j = 0; i < img.width * img.height; i++, j += 3) {
      frame.data[i * 4] = img.rgb[j];
      frame.data[i * 4 + 1] = img.rgb[j + 1];
      frame.data[i * 4 + 2] = img.rgb[j + 2];
      frame.data[i * 4 + 3] = 255;
    }
    ctx.putImageData(frame, 0, 0);

    parts.stage.removeAttribute('aria-busy');
    parts.stage.textContent = '';
    parts.stage.appendChild(canvas);
    parts.meta.textContent = 'NAYR-EMBLEM-1 · ' + stream.length + ' بايت';
  }

  function loadEngine() {
    return Promise.all([import('/nayr.js'), import('/nayr-wasm.js')])
      .then(function (mods) {
        var b64 = mods[1].NAYR_WASM_B64;
        var bytes = Uint8Array.from(atob(b64), function (c) { return c.charCodeAt(0); });
        return mods[0].Nayr.load(bytes);
      });
  }

  function start() {
    if (document.getElementById(SEC_ID)) return;
    var after = downloadCard();
    if (!after || !appName()) return;

    addStyle();
    var parts = build();
    after.parentNode.insertBefore(parts.card, after.nextSibling);

    var started = false;
    function go() {
      if (started) return;
      started = true;
      loadEngine()
        .then(function (nayr) { fill(parts, nayr); })
        .catch(function () {
          if (parts.card.parentNode) parts.card.parentNode.removeChild(parts.card);
        });
    }

    if ('IntersectionObserver' in window) {
      var io = new IntersectionObserver(function (entries) {
        for (var n = 0; n < entries.length; n++) {
          if (entries[n].isIntersecting) {
            io.disconnect();
            go();
            return;
          }
        }
      }, { rootMargin: '300px 0px' });
      io.observe(parts.card);
      // If the section is already on screen the observer fires immediately; if the
      // browser never fires it, load anyway after a short wait.
      setTimeout(function () { if (!started) { io.disconnect(); go(); } }, 2500);
    } else {
      go();
    }
  }

  function boot() {
    try {
      start();
    } catch (e) {
      var el = document.getElementById(SEC_ID);
      if (el && el.parentNode) el.parentNode.removeChild(el);
    }
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
