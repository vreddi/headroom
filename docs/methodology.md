# Methodology

How Headroom turns readings into conclusions. The code in `crates/assessment` implements exactly what
is written here.

## Principles

- **Evidence first.** A score needs measurements behind it. Without them the result is "not enough
  evidence", along with what is missing and why.
- **Reproducible.** The same readings and the same selection always give the same result.
- **Versioned.** Every score names its method. Any change that could alter a score bumps the version.
- **Separate dimensions.** Health, capability, headroom and stability are never merged into one number.

## Headroom: `headroom/0.2`

**Question:** how much more work fits right now?

1. Take the last 60 seconds of readings, normally 60 of them. At least 30 are required.
2. For each resource, take the 90th percentile (nearest rank) of the share in use. A sustained load
   counts and a single spike doesn't. With several devices of one kind, use the
   busiest. Graphics is the exception: use the processor with the most memory of its own, because
   that is where demanding work runs.
3. Free share = 100 − that value.
4. **Score = the free share of the tightest relevant resource, rounded.** It isn't an average,
   because spare processor time doesn't help when memory is full.

**Reference points:** 100 means nothing is in use. 0 means the tightest resource is exhausted.

**Relevant resources** come from the selected workloads, using the strongest demand among them. With
no selection, processor and memory are required and the graphics processor is expected.

| Situation                                  | Result                    |
| ------------------------------------------ | ------------------------- |
| Every relevant resource measured           | Score, medium confidence  |
| A _significant_ resource can't be measured | Score, low confidence     |
| A _critical_ resource can't be measured    | No score, with the reason |
| Fewer than 30 readings                     | Still measuring           |

There is no high confidence in this version. It describes the last minute, not how a particular
program would behave.

**Pressure bands:** at least 40% free is clear, 15% to 40% is building, and less than 15% is tight.
These are starting points chosen by judgment, not derived from data. Replace them once workload
measurements exist.

**Known limits**

- Processor time and memory are treated as equally important per percent.
- Memory counts what the operating system calls available. Commit limits and paging aren't included.
- Processor use says nothing about reduced clock speeds.

## Competition between workloads: part of `headroom/0.2`

A resource is contended when at least two selected workloads demand it and it is critical to at least
one of them. The wording follows the pressure measured now, and says "may" or "likely" because no
workload behavior has been measured. Contention doesn't change the score.

## Workload profiles

Each profile lists the resources it depends on, how strongly (_critical_ or _significant_), and how
each one becomes a bottleneck. These are qualitative judgments. They choose which evidence matters
and never add numbers.

Still to add, each once it can be based on measurement: performance expectations, workload-specific
interpretation, and predicted cost ("one more agent uses about 3 GB").

## Not scored yet

| Dimension  | Needs first                                                             |
| ---------- | ----------------------------------------------------------------------- |
| Health     | Temperatures with per-model limits, throttling state, drive wear        |
| Capability | A repeatable benchmark and a reference set for each workload            |
| Stability  | Results from sustained load: errors, throttling and variation over time |

## Changes

- `headroom/0.2`: graphics load and memory are measured on Windows. Readings are taken every second, so
  the minimum went from 15 to 30, which is still 30 seconds.
- `headroom/0.1`: first version, with processor and memory only.
