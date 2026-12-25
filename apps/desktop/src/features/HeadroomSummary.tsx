import type { Assessment, Evidence, Overview } from '../contracts';
import { formatPercent } from '../lib/format';
import { RESOURCE_LABELS } from '../lib/snapshot';

const CONFIDENCE = { low: 'low confidence', medium: 'medium confidence' };

export function HeadroomSummary({ overview }: { overview: Overview }) {
  const headroom = overview.assessments.find((a) => a.dimension === 'headroom');
  if (!headroom) return null;
  const { outcome } = headroom;

  return (
    <section className="panel summary" aria-labelledby="summary-heading">
      <div>
        <h2 id="summary-heading">{headroom.summary}</h2>
        {outcome.status === 'scored' && (
          <p className="score">
            Headroom score <strong>{outcome.score}</strong> of 100, {CONFIDENCE[outcome.confidence]}
          </p>
        )}
        {headroom.missing.length > 0 && (
          <ul className="missing">
            {headroom.missing.map((missing) => (
              <li key={missing.what}>
                <strong>{missing.what}:</strong> {missing.why}
              </li>
            ))}
          </ul>
        )}
      </div>
      {headroom.evidence.length > 0 && (
        <>
          <Gauges evidence={headroom.evidence} />
          <Method headroom={headroom} />
        </>
      )}
    </section>
  );
}

/** Each gauge is a room: the fill is what's in use, and the space above it is what's left. */
function Gauges({ evidence }: { evidence: Evidence[] }) {
  return (
    <ul className="gauges" aria-label="Free capacity over the last minute">
      {evidence.map((item) => (
        <li key={item.resource} className="gauge" data-pressure={item.pressure}>
          <div className="gauge-room">
            <div className="gauge-fill" style={{ transform: `translateY(${item.freePercent}%)` }} />
          </div>
          <p>
            {RESOURCE_LABELS[item.resource]}
            <span className="gauge-value">
              <strong>{formatPercent(item.freePercent)}</strong> free
            </span>
          </p>
        </li>
      ))}
    </ul>
  );
}

function Method({ headroom }: { headroom: Assessment }) {
  return (
    <details className="method">
      <summary>How this is worked out</summary>
      <p>
        Headroom looks at the last minute and takes the level each resource stayed under 90% of the
        time, so a brief spike doesn’t count. The score is what’s left on the tightest resource. 0
        means nothing is left, and 100 means nothing is in use.
      </p>
      <table>
        <thead>
          <tr>
            <th scope="col">Resource</th>
            <th scope="col">In use</th>
            <th scope="col">Free</th>
            <th scope="col">Readings</th>
          </tr>
        </thead>
        <tbody>
          {headroom.evidence.map((item) => (
            <tr key={item.resource}>
              <th scope="row">{RESOURCE_LABELS[item.resource]}</th>
              <td>{formatPercent(item.usedPercent)}</td>
              <td>{formatPercent(item.freePercent)}</td>
              <td>{item.samples}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="quiet">Method {headroom.methodology}</p>
    </details>
  );
}
