/*! analytics-for-laravel-rust: what only a browser knows. No cookies, no storage, no identifiers. */
(() => {
  'use strict';

  const ENDPOINT = '/_analytics/collect';
  const DOWNLOADS = /\.(pdf|zip|gz|tgz|rar|7z|dmg|exe|msi|pkg|deb|rpm|csv|xlsx?|docx?|pptx?|mp3|mp4|mov|avi|epub)$/i;

  // Automated browsers aren't visitors, and people can opt out for themselves:
  // localStorage.setItem('analytics_ignore', '1')
  let ignored = navigator.webdriver === true;
  try {
    ignored = ignored || localStorage.getItem('analytics_ignore') !== null;
  } catch {
    // Storage may be blocked; that is no reason not to count.
  }
  if (ignored) {
    window.analytics = { track() {} };
    return;
  }

  const send = (message) => {
    message.p = location.pathname;
    message.w = window.screen ? window.screen.width : undefined;
    const body = JSON.stringify(message);
    try {
      const queued = navigator.sendBeacon && navigator.sendBeacon(ENDPOINT, new Blob([body], { type: 'application/json' }));
      if (!queued) {
        fetch(ENDPOINT, { method: 'POST', body, keepalive: true, headers: { 'content-type': 'application/json' } }).catch(() => {});
      }
    } catch {
      // Counting must never break the page.
    }
  };

  // analytics.track('Signed up', { plan: 'team' })
  window.analytics = {
    track(name, details, options) {
      send({ t: 'event', n: String(name), m: details || {}, i: !(options && options.nonInteractive) });
    },
  };

  // <button data-analytics-event="Signed up" data-analytics-plan="team">
  // Clicks on links that lead away, and on files, are counted without any markup.
  document.addEventListener(
    'click',
    (click) => {
      const target = click.target instanceof Element ? click.target : null;
      if (!target) return;

      const marked = target.closest('[data-analytics-event]');
      if (marked) {
        const details = {};
        for (const { name, value } of marked.attributes) {
          if (name.startsWith('data-analytics-') && name !== 'data-analytics-event') {
            details[name.slice('data-analytics-'.length)] = value;
          }
        }
        window.analytics.track(marked.getAttribute('data-analytics-event'), details);
      }

      const link = target.closest('a[href]');
      if (!link || link.hasAttribute('data-analytics-ignore')) return;
      let url;
      try {
        url = new URL(link.href, location.href);
      } catch {
        return;
      }
      if (url.protocol !== 'http:' && url.protocol !== 'https:') return;

      // Only the host and the path are sent: a query may hold what identifies a person.
      if (url.host !== location.host) {
        send({ t: 'event', n: 'Outbound Link', m: { url: url.host + url.pathname }, i: false });
      } else if (DOWNLOADS.test(url.pathname)) {
        send({ t: 'event', n: 'File Download', m: { file: url.pathname }, i: false });
      }
    },
    true,
  );

  // How fast the page was for this visitor: the Core Web Vitals, sent once when the page is left.
  const supported = (window.PerformanceObserver && PerformanceObserver.supportedEntryTypes) || [];
  const speed = { t: 'speed' };
  const watch = (type, each, options) => {
    if (!supported.includes(type)) return;
    try {
      new PerformanceObserver((list) => list.getEntries().forEach(each)).observe({ type, buffered: true, ...options });
    } catch {
      // An entry type the browser lists but refuses is simply not measured.
    }
  };

  // A page opened in a background tab paints when it is looked at, which says nothing.
  const visibleFromTheStart = document.visibilityState === 'visible';
  const navigation = performance.getEntriesByType && performance.getEntriesByType('navigation')[0];
  if (navigation && navigation.responseStart > 0) speed.ttfb = navigation.responseStart;

  if (visibleFromTheStart) {
    watch('paint', (entry) => {
      if (entry.name === 'first-contentful-paint') speed.fcp = entry.startTime;
    });
    let largestIsFinal = false;
    watch('largest-contentful-paint', (entry) => {
      if (!largestIsFinal) speed.lcp = entry.startTime;
    });
    // The largest paint is final once the visitor does something.
    for (const type of ['keydown', 'pointerdown']) {
      addEventListener(type, () => (largestIsFinal = true), { once: true, capture: true });
    }
  }

  // Layout shift: the worst burst of shifts, where a burst ends after a second of calm or five seconds.
  let burst = 0;
  let burstStart = 0;
  let burstEnd = 0;
  watch('layout-shift', (entry) => {
    if (entry.hadRecentInput) return;
    if (burst && entry.startTime - burstEnd < 1000 && entry.startTime - burstStart < 5000) {
      burst += entry.value;
    } else {
      burst = entry.value;
      burstStart = entry.startTime;
    }
    burstEnd = entry.startTime;
    speed.cls = Math.max(speed.cls || 0, burst);
  });
  if (supported.includes('layout-shift')) speed.cls = 0;

  // Interaction to next paint: the slowest interaction, leaving out one in fifty as an outlier.
  const interactions = new Map();
  watch(
    'event',
    (entry) => {
      if (!entry.interactionId) return;
      interactions.set(entry.interactionId, Math.max(interactions.get(entry.interactionId) || 0, entry.duration));
    },
    { durationThreshold: 40 },
  );
  const interactionToNextPaint = () => {
    const slowest = [...interactions.values()].sort((a, b) => b - a);
    return slowest[Math.min(slowest.length - 1, Math.floor(slowest.length / 50))];
  };

  let sent = false;
  const report = () => {
    if (sent) return;
    sent = true;
    const inp = interactionToNextPaint();
    if (inp !== undefined) speed.inp = inp;
    // Where the time of the load went, and over what kind of connection.
    if (navigation) {
      speed.dns = navigation.domainLookupEnd - navigation.domainLookupStart;
      speed.con = navigation.connectEnd - navigation.connectStart;
      if (navigation.domContentLoadedEventEnd > 0) speed.dom = navigation.domContentLoadedEventEnd;
      if (navigation.loadEventEnd > 0) speed.load = navigation.loadEventEnd;
    }
    if (navigator.connection && navigator.connection.effectiveType) speed.net = navigator.connection.effectiveType;
    if (speed.lcp !== undefined || speed.ttfb !== undefined || speed.fcp !== undefined) send(speed);
  };
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') report();
  });
  addEventListener('pagehide', report);

  // Page changes without a full load, as Inertia makes them: from the click to the new page.
  let changeStarted = 0;
  let changeSucceeded = false;
  document.addEventListener('inertia:start', (event) => {
    const visit = (event.detail && event.detail.visit) || {};
    const isAPageChange = (visit.method || 'get') === 'get' && !visit.prefetch && !(visit.only && visit.only.length);
    changeStarted = isAPageChange ? performance.now() : 0;
    changeSucceeded = false;
  });
  document.addEventListener('inertia:success', () => (changeSucceeded = true));
  document.addEventListener('inertia:finish', () => {
    if (!changeStarted || !changeSucceeded) return;
    const took = performance.now() - changeStarted;
    changeStarted = 0;
    // After the new page is in place, so that the time is counted for it.
    setTimeout(() => send({ t: 'nav', ms: took }), 0);
  });

  // Errors in the page's scripts: the message and the place, a few a page at most. The server
  // takes out of a message what could identify somebody before it stores it.
  let errorsLeft = 5;
  const reported = new Set();
  const reportError = (message, source, line, column) => {
    const text = String(message || '').slice(0, 300);
    const key = text + source + line;
    if (!text || errorsLeft <= 0 || reported.has(key)) return;
    reported.add(key);
    errorsLeft -= 1;
    send({ t: 'error', msg: text, src: source || '', line: line || 0, col: column || 0 });
  };
  addEventListener('error', (event) => {
    // A failed image or stylesheet also fires `error`, without a message: that isn't a script's error.
    if (event.message) reportError(event.message, event.filename, event.lineno, event.colno);
  });
  addEventListener('unhandledrejection', (event) => {
    const reason = event.reason;
    reportError((reason && (reason.message || reason.toString())) || 'Unhandled promise rejection', '', 0, 0);
  });
})();
