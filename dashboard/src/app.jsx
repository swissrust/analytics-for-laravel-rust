import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';

const PERIODS = [
  ['today', 'Today'],
  ['yesterday', 'Yesterday'],
  ['7d', '7 days'],
  ['30d', '30 days'],
  ['month', 'This month'],
  ['12mo', '12 months'],
];
const METRICS = [
  ['visitors', 'Visitors'],
  ['visits', 'Visits'],
  ['pageviews', 'Page views'],
];
const TOKEN_KEY = 'analytics_token';

const number = new Intl.NumberFormat('en');
const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 });
const count = (value) => (value >= 10000 ? compact.format(value) : number.format(value));
const duration = (seconds) => {
  const whole = Math.round(seconds);
  return whole >= 60 ? `${Math.floor(whole / 60)}m ${String(whole % 60).padStart(2, '0')}s` : `${whole}s`;
};
const change = (now, before) => {
  if (!before) return null;
  const percent = Math.round(((now - before) / before) * 100);
  return `${percent > 0 ? '+' : ''}${percent}% vs. before`;
};

function useReport(period, filter, token, onDenied) {
  const [report, setReport] = useState(null);
  const [live, setLive] = useState(null);
  const [error, setError] = useState(null);

  const load = useCallback(async () => {
    const query = new URLSearchParams({ period, ...filter });
    const headers = token ? { authorization: `Bearer ${token}` } : {};
    try {
      const [stats, now] = await Promise.all([
        fetch(`/_analytics/api/stats?${query}`, { headers }),
        fetch('/_analytics/api/live', { headers }),
      ]);
      if (stats.status === 404) return onDenied();
      if (!stats.ok) throw new Error(`The report couldn't be read (${stats.status}).`);
      setReport(await stats.json());
      setLive(now.ok ? (await now.json()).visitors : null);
      setError(null);
    } catch (problem) {
      setError(problem.message);
    }
  }, [period, JSON.stringify(filter), token]);

  useEffect(() => {
    load();
    const timer = setInterval(load, 60000);
    return () => clearInterval(timer);
  }, [load]);

  return { report, live, error };
}

function Chart({ points, label, format = count }) {
  const box = useRef(null);
  const [hover, setHover] = useState(null);
  const width = 1000;
  const height = 240;
  const pad = { top: 12, right: 8, bottom: 24, left: 52 };
  const values = points.map((point) => point.value);
  const top = Math.max(0, ...values.filter((value) => value != null));
  const ceiling = top > 0 ? niceCeiling(top) : 4;
  const x = (index) => pad.left + (points.length < 2 ? 0.5 : index / (points.length - 1)) * (width - pad.left - pad.right);
  const y = (value) => pad.top + (1 - value / ceiling) * (height - pad.top - pad.bottom);
  // A step without a measurement is a gap in the line, not a zero.
  const runs = [];
  values.forEach((value, index) => {
    if (value == null) return;
    const last = runs[runs.length - 1];
    if (last && last[last.length - 1] === index - 1) last.push(index);
    else runs.push([index]);
  });
  const every = Math.max(1, Math.ceil(points.length / 8));
  const short = (at) => (at.length > 10 ? at.slice(11) : at.length > 7 ? at.slice(5) : at);

  const move = (event) => {
    const bounds = box.current.getBoundingClientRect();
    const position = ((event.clientX - bounds.left) / bounds.width) * width;
    const index = Math.round(((position - pad.left) / (width - pad.left - pad.right)) * (points.length - 1));
    setHover(Math.min(points.length - 1, Math.max(0, index)));
  };

  if (!points.length) return null;
  return (
    <div className="chart" ref={box} onPointerMove={move} onPointerLeave={() => setHover(null)}>
      <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" role="img" aria-label={`${label} over time`}>
        {[0, 1, 2, 3, 4].map((step) => {
          const value = (ceiling / 4) * step;
          return (
            <g key={step}>
              <line x1={pad.left} x2={width - pad.right} y1={y(value)} y2={y(value)} stroke="var(--rule)" strokeWidth="1" vectorEffect="non-scaling-stroke" />
              <text x={pad.left - 8} y={y(value) + 4} textAnchor="end">{format(value)}</text>
            </g>
          );
        })}
        {points.map((point, index) =>
          index % every === 0 ? (
            <text key={point.at} x={x(index)} y={height - 4} textAnchor={index === 0 ? 'start' : index === points.length - 1 ? 'end' : 'middle'}>{short(point.at)}</text>
          ) : null,
        )}
        {runs.map((run) => {
          const line = run.map((index, position) => `${position ? 'L' : 'M'}${x(index).toFixed(1)},${y(values[index]).toFixed(1)}`).join('');
          const area = `${line}L${x(run[run.length - 1])},${y(0)}L${x(run[0])},${y(0)}Z`;
          return (
            <g key={run[0]}>
              <path d={area} fill="var(--wash)" />
              <path d={line} fill="none" stroke="var(--accent)" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
            </g>
          );
        })}
        {hover !== null && values[hover] != null && (
          <line x1={x(hover)} x2={x(hover)} y1={pad.top} y2={y(0)} stroke="var(--ink)" strokeWidth="1" vectorEffect="non-scaling-stroke" />
        )}
      </svg>
      {hover !== null && (
        <div className="tip" style={{ left: `${(x(hover) / width) * 100}%`, top: `${(y(values[hover] ?? 0) / height) * 100}%` }}>
          {points[hover].at} · {values[hover] == null ? 'not measured' : `${format(values[hover])} ${label}`}
        </div>
      )}
    </div>
  );
}

// The next round number above a value, so that the axis has labels worth reading.
function niceCeiling(value) {
  const magnitude = 10 ** Math.floor(Math.log10(value));
  const step = [1, 2, 4, 5, 8, 10].find((candidate) => candidate * magnitude >= value) || 10;
  return step * magnitude;
}

function Rows({ rows, name = 'name', columns, onPick, empty }) {
  if (!rows || !rows.length) return <p className="empty">{empty || 'Nothing yet.'}</p>;
  const most = Math.max(1, ...rows.map((row) => row[columns[0][0]] || 0));
  const shown = rows.slice(0, 10);
  return (
    <table>
      <thead>
        <tr>
          <th></th>
          {columns.map(([key, title]) => <th key={key}>{title}</th>)}
        </tr>
      </thead>
      <tbody>
        {shown.map((row) => (
          <tr
            key={row[name]}
            className={onPick ? 'pick' : undefined}
            tabIndex={onPick ? 0 : undefined}
            onClick={onPick && (() => onPick(row[name]))}
            onKeyDown={onPick && ((event) => event.key === 'Enter' && onPick(row[name]))}
          >
            <td title={row[name]}>
              <i className="bar" style={{ width: `${((row[columns[0][0]] || 0) / most) * 100}%` }} />
              <span>{row[name]}</span>
            </td>
            {columns.map(([key, , format]) => <td key={key}>{row[key] == null ? '–' : (format || count)(row[key])}</td>)}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Panel({ title, tabs, children }) {
  const [tab, setTab] = useState(0);
  return (
    <section>
      <div>
        <h2>{title}</h2>
        {tabs.length > 1 && (
          <div className="tabs">
            {tabs.map((name, index) => (
              <button key={name} aria-pressed={tab === index} onClick={() => setTab(index)}>{name}</button>
            ))}
          </div>
        )}
      </div>
      {children(tab)}
    </section>
  );
}

const RATINGS = { good: ['good', 'Good'], 'needs improvement': ['fair', 'Needs improvement'], poor: ['poor', 'Poor'] };
const seconds = (value) => (value == null ? '–' : value >= 1000 ? `${(value / 1000).toFixed(2)} s` : `${Math.round(value)} ms`);
const VITALS = {
  LCP: ['Largest paint', 'When the main content was visible', seconds],
  INP: ['Reaction', 'How long the page took to react to a click or a key', seconds],
  CLS: ['Layout shift', 'How much the page jumped around while loading', (value) => (value == null ? '–' : value.toFixed(2))],
  FCP: ['First paint', 'When anything was visible at all', seconds],
  TTFB: ['First byte', 'How long the network and the server took to answer', seconds],
};
const rating = (value) => (RATINGS[value] || [])[1] || '–';

function VitalCard({ vital }) {
  const [title, hint, format] = VITALS[vital.name];
  const [tone, words] = RATINGS[vital.rating];
  const shares = [['good', vital.good, 'good'], ['fair', vital.needs_improvement, 'fair'], ['poor', vital.poor, 'poor']];
  return (
    <div className={`vital ${tone}`} title={hint}>
      <small>{title} · {vital.name}</small>
      <b>{format(vital.p75)}</b>
      <small>{words} for 3 in 4 visitors</small>
      <div className="shares" role="img" aria-label={`${vital.good}% good, ${vital.needs_improvement}% fair, ${vital.poor}% poor`}>
        {shares.map(([key, share]) => (share > 0 ? <i key={key} className={key} style={{ flexGrow: share }} /> : null))}
      </div>
      <div className="legend">
        {shares.map(([key, share, word]) => <span key={key}><i className={key} />{word} {share}%</span>)}
      </div>
      <small>Half under {format(vital.p50)} · 1 in 20 over {format(vital.p95)}</small>
    </div>
  );
}

function Loading({ loading }) {
  const phases = [
    ['DNS', loading.dns_ms, 'Looking up the name'],
    ['Connected', loading.connect_ms == null || loading.dns_ms == null ? null : loading.dns_ms + loading.connect_ms, 'With the TLS handshake'],
    ['First byte', loading.ttfb_ms, 'Network and server'],
    ['Document ready', loading.dom_ms, 'Read, and its scripts ran'],
    ['Loaded', loading.load_ms, 'Everything the page asked for'],
  ].filter(([, at]) => at != null);
  const end = Math.max(1, ...phases.map(([, at]) => at));
  return (
    <table>
      <thead><tr><th></th><th>After</th></tr></thead>
      <tbody>
        {phases.map(([name, at, hint]) => (
          <tr key={name}>
            <td title={hint}><i className="bar" style={{ width: `${(at / end) * 100}%` }} /><span>{name}</span></td>
            <td>{seconds(at)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function RealUsers({ speed, errors, pick }) {
  const [metric, setMetric] = useState('lcp_ms');
  if (!speed) {
    return (
      <section className="wide">
        <div><h2>Real users</h2></div>
        <p className="empty">Add the script to your pages to see how fast they are for real visitors, on their devices and networks: <code>&lt;script defer src="/_analytics/script.js"&gt;&lt;/script&gt;</code></p>
        <Errors errors={errors} />
      </section>
    );
  }
  const charted = { lcp_ms: ['LCP', seconds], inp_ms: ['INP', seconds], cls: ['CLS', (value) => value.toFixed(2)] };
  const columns = [
    ['samples', 'Loads'],
    ['lcp_ms', 'LCP', seconds],
    ['inp_ms', 'INP', seconds],
    ['cls', 'CLS', (value) => value.toFixed(2)],
    ['ttfb_ms', 'First byte', seconds],
    ['rating', '', rating],
  ];
  return (
    <>
      <section className="wide">
        <div>
          <h2>Real users</h2>
          <span className="note">{count(speed.samples)} page loads measured in visitors' browsers · 75th percentile</span>
        </div>
        <div className="vitals">{speed.vitals.map((vital) => <VitalCard key={vital.name} vital={vital} />)}</div>
        <div className="tabs">
          {Object.entries(charted).map(([key, [name]]) => (
            <button key={key} aria-pressed={metric === key} onClick={() => setMetric(key)}>{name} over time</button>
          ))}
        </div>
        <Chart points={speed.series.map((point) => ({ at: point.at, value: point[metric] }))} label={charted[metric][0]} format={charted[metric][1]} />
      </section>
      <div className="grid">
        <Panel title="Slow for whom" tabs={['Page', 'Device', 'Browser', 'Country', 'Connection']}>
          {(tab) => (
            <Rows
              rows={[speed.pages, speed.devices, speed.browsers, speed.countries, speed.connections][tab]}
              name={tab === 0 ? 'path' : 'name'}
              columns={columns}
              onPick={tab < 4 ? pick(['path', 'device', 'browser', 'country'][tab]) : undefined}
              empty={tab === 3 ? 'Countries need a proxy that names them.' : tab === 4 ? 'Not every browser tells its kind of connection.' : undefined}
            />
          )}
        </Panel>
        <Panel title="Where a load's time goes" tabs={['Page loads', 'Page changes']}>
          {(tab) =>
            tab === 0 ? (
              speed.loading ? <Loading loading={speed.loading} /> : <p className="empty">Nothing yet.</p>
            ) : speed.page_changes ? (
              <table>
                <thead><tr><th></th><th>Took</th></tr></thead>
                <tbody>
                  {[['Half of them under', speed.page_changes.p50_ms], ['3 in 4 under', speed.page_changes.p75_ms], ['1 in 20 over', speed.page_changes.p95_ms]].map(([name, ms]) => (
                    <tr key={name}><td><span>{name}</span></td><td>{seconds(ms)}</td></tr>
                  ))}
                  <tr><td><span>Changes measured</span></td><td>{count(speed.page_changes.samples)}</td></tr>
                </tbody>
              </table>
            ) : (
              <p className="empty">Page changes without a full load, as Inertia makes them, are timed here.</p>
            )
          }
        </Panel>
      </div>
      <section className="wide"><div><h2>Errors in visitors' browsers</h2></div><Errors errors={errors} /></section>
    </>
  );
}

function Errors({ errors }) {
  if (!errors || !errors.length) return <p className="empty">No script failed for a visitor.</p>;
  return (
    <table className="errors">
      <thead><tr><th></th><th>Times</th><th>Visitors</th><th>Browsers</th></tr></thead>
      <tbody>
        {errors.slice(0, 15).map((error) => (
          <tr key={error.message + error.source}>
            <td title={`${error.message}\n${error.pages.join(', ')}`}>
              <span><strong>{error.message}</strong>{error.source && <em> {error.source}</em>}</span>
            </td>
            <td>{count(error.count)}</td>
            <td>{count(error.visitors)}</td>
            <td>{error.browsers.join(', ')}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Funnels({ funnels }) {
  if (!funnels.length) return <p className="empty">Name a funnel with analytics::funnel(..) to see where visitors drop out.</p>;
  return (
    <div className="funnel">
      {funnels.map((funnel) => (
        <div key={funnel.name}>
          <strong>{funnel.name}</strong>
          <ol>
            {funnel.steps.map((step, index) => (
              <li key={index}>
                <div className="step">
                  <span>{index + 1}. {step.step}</span>
                  <span>{count(step.visitors)} · {step.overall_rate}%</span>
                </div>
                <div className="track"><i style={{ width: `${step.overall_rate}%` }} /></div>
              </li>
            ))}
          </ol>
        </div>
      ))}
    </div>
  );
}

function Dashboard({ token, onDenied }) {
  const [period, setPeriod] = useState('7d');
  const [metric, setMetric] = useState('visitors');
  const [filter, setFilter] = useState({});
  const { report, live, error } = useReport(period, filter, token, onDenied);
  const pick = (key) => (value) => setFilter((current) => ({ ...current, [key]: value }));
  const drop = (key) => setFilter(({ [key]: _, ...rest }) => rest);
  const visitors = [['visitors', 'Visitors'], ['bounce_rate', 'Bounce', (value) => `${value}%`]];
  const label = useMemo(() => METRICS.find(([key]) => key === metric)[1], [metric]);

  if (error) return <p className="empty">{error}</p>;
  if (!report) return <p className="empty">Reading…</p>;
  const { totals, previous } = report;

  return (
    <>
      <header>
        <h1>Analytics<small>{report.period.from === report.period.to ? report.period.from : `${report.period.from} – ${report.period.to}`}</small></h1>
        {live !== null && <div className="live"><i className="dot" /><b>{live}</b> on the site now</div>}
      </header>
      <nav aria-label="Time span">
        {PERIODS.map(([key, title]) => (
          <button key={key} aria-pressed={period === key} onClick={() => setPeriod(key)}>{title}</button>
        ))}
      </nav>
      <div className="chips">
        {Object.entries(filter).map(([key, value]) => (
          <button key={key} className="chip" onClick={() => drop(key)} title="Remove this filter">
            <span>{key}</span>{value} ×
          </button>
        ))}
      </div>
      <dl className="tiles">
        {METRICS.map(([key, title]) => (
          <button key={key} className="tile" aria-pressed={metric === key} onClick={() => setMetric(key)}>
            <dt>{title}</dt>
            <dd>{count(totals[key])}</dd>
            <em>{(previous && change(totals[key], previous[key])) || ' '}</em>
          </button>
        ))}
        <div className="tile"><dt>Bounce rate</dt><dd>{totals.bounce_rate}%</dd><em>{previous && previous.visits ? `${previous.bounce_rate}% before` : ' '}</em></div>
        <div className="tile"><dt>Visit length</dt><dd>{duration(totals.visit_seconds)}</dd><em>{totals.views_per_visit} pages a visit</em></div>
      </dl>
      <Chart points={report.series.map((point) => ({ at: point.at, value: point[metric] }))} label={label.toLowerCase()} />
      <div className="grid">
        <Panel title="Pages" tabs={['Top', 'Entry', 'Exit']}>
          {(tab) => {
            const key = ['visitors', 'entries', 'exits'][tab];
            const rows = [...report.pages].sort((a, b) => b[key] - a[key]).filter((page) => page[key] > 0);
            const columns = tab === 0
              ? [['visitors', 'Visitors'], ['pageviews', 'Views'], ['seconds', 'Time', duration]]
              : [[key, tab === 1 ? 'Entries' : 'Exits'], ['visitors', 'Visitors']];
            return <Rows rows={rows} name="path" columns={columns} onPick={pick('path')} />;
          }}
        </Panel>
        <Panel title="Sources" tabs={['Source', 'Channel', 'Campaign']}>
          {(tab) => <Rows rows={[report.sources, report.channels, report.campaigns][tab]} columns={visitors} onPick={pick(['source', 'channel', 'campaign'][tab])} />}
        </Panel>
        <Panel title="Places" tabs={['Country', 'Language']}>
          {(tab) => (
            <Rows
              rows={[report.countries, report.languages][tab]}
              columns={visitors}
              onPick={pick(['country', 'language'][tab])}
              empty={tab === 0 ? 'Countries need a proxy that names them, such as Cloudflare.' : undefined}
            />
          )}
        </Panel>
        <Panel title="Devices" tabs={['Device', 'Browser', 'System', 'Screen']}>
          {(tab) => (
            <Rows
              rows={[report.devices, report.browsers, report.systems, report.screens][tab]}
              columns={visitors}
              onPick={tab < 3 ? pick(['device', 'browser', 'os'][tab]) : undefined}
              empty={tab === 3 ? 'Screen sizes need the script.' : undefined}
            />
          )}
        </Panel>
        <Panel title="Goals and events" tabs={['Goals', 'Events', 'Funnels']}>
          {(tab) =>
            tab === 2 ? (
              <Funnels funnels={report.funnels} />
            ) : (
              <Rows
                rows={[report.goals, report.events][tab]}
                columns={[['visitors', 'Visitors'], ['count', 'Times'], ['conversion_rate', 'Of all', (value) => `${value}%`]]}
                empty={tab === 0 ? 'Name a goal with analytics::goal(..) to see how many visitors reach it.' : 'Record events with analytics::event(..).'}
              />
            )
          }
        </Panel>
        <Panel title="Pages that weren't found" tabs={['Asked for']}>
          {() => <Rows rows={report.not_found} columns={[['count', 'Times']]} empty="No page was asked for that doesn't exist." />}
        </Panel>
      </div>
      <RealUsers speed={report.speed} errors={report.errors} pick={pick} />
      <footer>Counted on the server, without cookies. A visitor is a number that changes every day.</footer>
    </>
  );
}

function App() {
  const [token, setToken] = useState(() => sessionStorage.getItem(TOKEN_KEY) || '');
  const [denied, setDenied] = useState(false);
  const [typed, setTyped] = useState('');

  if (denied) {
    const enter = (event) => {
      event.preventDefault();
      sessionStorage.setItem(TOKEN_KEY, typed.trim());
      setToken(typed.trim());
      setDenied(false);
    };
    return (
      <form onSubmit={enter}>
        <h1>Analytics</h1>
        <p>{token ? 'That token doesn’t open the numbers.' : 'Enter the token (ANALYTICS_TOKEN) to read the numbers.'} It stays in this tab only.</p>
        <input type="password" autoFocus autoComplete="off" aria-label="Token" value={typed} onChange={(event) => setTyped(event.target.value)} />
        <button>Open</button>
      </form>
    );
  }
  return <Dashboard token={token} onDenied={() => setDenied(true)} />;
}

createRoot(document.getElementById('root')).render(<App />);
