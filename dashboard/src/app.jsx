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

function Chart({ series, metric, label }) {
  const box = useRef(null);
  const [hover, setHover] = useState(null);
  const width = 1000;
  const height = 240;
  const pad = { top: 12, right: 8, bottom: 24, left: 44 };
  const values = series.map((point) => point[metric]);
  const top = Math.max(4, ...values);
  const ceiling = Math.ceil(top / 4) * 4;
  const x = (index) => pad.left + (series.length < 2 ? 0.5 : index / (series.length - 1)) * (width - pad.left - pad.right);
  const y = (value) => pad.top + (1 - value / ceiling) * (height - pad.top - pad.bottom);
  const line = values.map((value, index) => `${index ? 'L' : 'M'}${x(index).toFixed(1)},${y(value).toFixed(1)}`).join('');
  const area = `${line}L${x(values.length - 1)},${y(0)}L${x(0)},${y(0)}Z`;
  const every = Math.max(1, Math.ceil(series.length / 8));
  const short = (at) => (at.length > 10 ? at.slice(11) : at.length > 7 ? at.slice(5) : at);

  const move = (event) => {
    const bounds = box.current.getBoundingClientRect();
    const position = ((event.clientX - bounds.left) / bounds.width) * width;
    const index = Math.round(((position - pad.left) / (width - pad.left - pad.right)) * (series.length - 1));
    setHover(Math.min(series.length - 1, Math.max(0, index)));
  };

  if (!series.length) return null;
  return (
    <div className="chart" ref={box} onPointerMove={move} onPointerLeave={() => setHover(null)}>
      <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" role="img" aria-label={`${label} over time`}>
        {[0, 1, 2, 3, 4].map((step) => {
          const value = (ceiling / 4) * step;
          return (
            <g key={step}>
              <line x1={pad.left} x2={width - pad.right} y1={y(value)} y2={y(value)} stroke="var(--rule)" strokeWidth="1" vectorEffect="non-scaling-stroke" />
              <text x={pad.left - 8} y={y(value) + 4} textAnchor="end">{count(value)}</text>
            </g>
          );
        })}
        {series.map((point, index) =>
          index % every === 0 ? (
            <text key={point.at} x={x(index)} y={height - 4} textAnchor={index === 0 ? 'start' : index === series.length - 1 ? 'end' : 'middle'}>{short(point.at)}</text>
          ) : null,
        )}
        <path d={area} fill="var(--wash)" />
        <path d={line} fill="none" stroke="var(--accent)" strokeWidth="2" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
        {hover !== null && (
          <line x1={x(hover)} x2={x(hover)} y1={pad.top} y2={y(0)} stroke="var(--ink)" strokeWidth="1" vectorEffect="non-scaling-stroke" />
        )}
      </svg>
      {hover !== null && (
        <div className="tip" style={{ left: `${(x(hover) / width) * 100}%`, top: `${(y(values[hover]) / height) * 100}%` }}>
          {series[hover].at} · {number.format(values[hover])} {label.toLowerCase()}
        </div>
      )}
    </div>
  );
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
const rate = (value, good, poor) => (value == null ? null : value <= good ? 'good' : value <= poor ? 'needs improvement' : 'poor');

function Vital({ title, value, rating }) {
  const [tone, words] = RATINGS[rating] || ['', 'Not measured'];
  return (
    <div className={`vital ${tone}`}>
      <small>{title}</small>
      <b>{value ?? '–'}</b>
      <small>{words}</small>
    </div>
  );
}

function Speed({ speed, onPick }) {
  if (!speed) {
    return <p className="empty">Add the script to your pages to see how fast they are for real visitors.</p>;
  }
  const ms = (value) => (value == null ? null : `${(value / 1000).toFixed(2)} s`);
  return (
    <>
      <div className="vitals">
        <Vital title="Largest paint (LCP)" value={ms(speed.lcp_ms)} rating={rate(speed.lcp_ms, 2500, 4000)} />
        <Vital title="Reaction (INP)" value={speed.inp_ms == null ? null : `${Math.round(speed.inp_ms)} ms`} rating={rate(speed.inp_ms, 200, 500)} />
        <Vital title="Layout shift (CLS)" value={speed.cls == null ? null : speed.cls.toFixed(2)} rating={rate(speed.cls, 0.1, 0.25)} />
      </div>
      <Rows
        rows={speed.pages}
        name="path"
        onPick={onPick}
        columns={[
          ['samples', 'Loads'],
          ['lcp_ms', 'LCP', (value) => `${(value / 1000).toFixed(1)}s`],
          ['rating', 'Rating', (value) => (RATINGS[value] || [])[1] || '–'],
        ]}
      />
    </>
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
      <Chart series={report.series} metric={metric} label={label} />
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
        <Panel title="Speed for visitors" tabs={['Vitals', 'Not found']}>
          {(tab) =>
            tab === 0 ? (
              <Speed speed={report.speed} onPick={pick('path')} />
            ) : (
              <Rows rows={report.not_found} columns={[['count', 'Times']]} empty="No page was asked for that doesn't exist." />
            )
          }
        </Panel>
      </div>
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
