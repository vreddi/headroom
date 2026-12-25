import type { Assessment, Dimension } from '../contracts';

const NAMES: Record<Dimension, string> = {
  headroom: 'Headroom',
  health: 'Health',
  capability: 'Capability',
  stability: 'Stability',
};

/** The dimensions that have no scoring method yet, and what each one is waiting for. */
export function OtherDimensions({ assessments }: { assessments: Assessment[] }) {
  return (
    <section className="panel" aria-labelledby="dimensions-heading">
      <h2 id="dimensions-heading">Not scored yet</h2>
      <div className="dimensions">
        {assessments
          .filter((assessment) => assessment.dimension !== 'headroom')
          .map((assessment) => (
            <article key={assessment.dimension}>
              <h3>{NAMES[assessment.dimension]}</h3>
              <p>{assessment.summary}</p>
              <ul className="missing">
                {assessment.missing.map((missing) => (
                  <li key={missing.what}>
                    <strong>{missing.what}:</strong> {missing.why}
                  </li>
                ))}
              </ul>
            </article>
          ))}
      </div>
    </section>
  );
}
