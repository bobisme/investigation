# Report figures

Use a figure when it makes a comparison, trend or sequence easier to see.
State the finding and cite its evidence in the report as usual. Add a
standalone `chart` fence below that paragraph. The viewer and the offline
web export handle layout, colors, labels and links. No image files or scripts
are needed. Run `investigation report check report.md` before submitting.

## Use a draft suggestion

A finding in `investigation report draft` can include one optional
`~~~chart` inside its material block. Check the row labels, units and scope.
Move just the chart fence and its contents beside the finding, or discard it
with the notes. Keep the decisive quote directly below its citation.

The draft uses explicit baseline, treatment and reversal roles when available.
Otherwise it looks for two to six current measurements the same conclusion
cites, with matching known workload, statistic and unit. The labels must be
clear from single rows in one visible source, such as `Index | 22 ms`.
The draft skips ambiguous or flagged comparisons. It never infers which
direction is better. You can still write a figure by hand.

## Reuse a comparison already in the evidence

For an answer backed by text observations, the draft can offer an explicit
before/after pair from a verified quote or a change stated in the observation,
such as “Median lookup time fell from 27 to 15 ms.” A single pair gets bars.
Several comparable rows get a heatmap. The caption links to the observation
with “Reported in”. Treat the labels and interpretation as proposals.
Check the scope and any differences between runs before keeping a figure.

You can capture multiple benchmark rows with one observation. For example,
attach this CSV as a source.

```csv
workload,before_ms,after_ms
lookup,27,15
write,4,6
```

Run `investigation observation add 'Lookup sped up and writes slowed' --source src-ID --lines 2-3`.
Use the returned observation as support for the relevant conclusion.
The draft can read the header and use only the cited rows.
This records the passage as a single observation. Where individual readings
need their own validity or are used in calculations, record measurements
with `--value` and `--unit` in a batch instead.

~~~chart
title: Lookup improved but writes slowed
source: obs-ID
unit: ms
type: heatmap
series: Before, After
data:
  lookup: 27, 15
  write: 4, 6
~~~

With `source: obs-ID`, keep the unit, layout, labels and values in the
suggested order. You can change the title. The checker compares the rows
with the reported comparison. It cannot verify the observation's accuracy
or the meaning of the title. The viewer withholds the plot if the evidence
changes or becomes unavailable.

Suggestions use a bounded set of formats. Examples include `before=27 ms after=15 ms`,
`Lookup: 27 → 15 ms` and three-column CSV, TSV or pipe tables with explicitly
labeled before and after columns. The unit may be in the header or in both cells.
The draft considers up to 12 supporting text observations, 16 KiB of quoted text
per observation and six pairs per figure. A bare “vs” does not establish order.

## Compare existing measurements

Replace the IDs with active, valid measured observations in this case.
The web view fetches the values, infers the unit and links to each observation.
This is the entire figure.

~~~chart
title: Request latency
Before: obs-a
After: obs-b
~~~

The default is a comparison. Add `type: before-after` for a percentage change
from the first row to the second when the baseline is positive. Add
`lower-is-better: true` for latency or `lower-is-better: false` for throughput
to label the direction. Omit it when neither direction is preferable.

## Read a retained table

Use the original file with `source: src-…` or choose a specific retained
artifact with `source: art-…`. Name the columns exactly. Here the table has
one row per batch size and variant. Omit `series` for one value per x.

~~~chart
type: line
title: Median runtime by batch size
source: src-a
x: batch_size
y: median_ms
series: variant
unit: ms
~~~

Use a UTF-8 CSV or TSV with a header, at most 1 MiB, one physical line per
row. Double quotes can enclose fields. Escape a quote by doubling it. Select a
small table with one value for every x and series pair. The renderer preserves
first appearance order and does no aggregation or interpolation.

## Supply values directly

If the numbers only exist in prose, give the unit once. The caption identifies
author-supplied values. An optional annotation uses the exact row label.

~~~chart
type: stacked
title: Request time
unit: ms
series: Parse, Execute, Export
data:
  Cold: 12, 9, 3
  Warm: 1, 8, 3
annotate:
  Warm: Parsed input was cached.
~~~

Numeric rows can also use observation IDs in place of all numbers. Keep
one unit throughout. The unindented shorthand only works for single
observation IDs. Under `data:`, indent each row and separate values with
commas in the order of the series names.

| Type | When to use it | Input |
| --- | --- | --- |
| `comparison` | Compare magnitudes | One value per label |
| `before-after` | Show a change | Two rows, earlier first |
| `line` | Follow a trend | Increasing numeric x labels |
| `scatter` | See the spread | Numeric x labels in any order |
| `stacked` | Show parts of a total | At least two nonnegative series |
| `heatmap` | Scan a matrix | At least two nonnegative series |
| `flow` | Explain a process | Ordered labels and text |
| `timeline` | Trace events | Ordered labels and text |

~~~chart
type: timeline
title: When the slowdown appeared
data:
  Initial run: Both workloads ran at the same speed.
  Larger batch: The export step began to dominate.
  Follow-up: The gap disappeared with export disabled.
~~~

## Limits and evidence

Each block takes up to 16 KiB, 2–64 distinct row labels, up to six series and
160 printable characters per label or cell. Write one option per line.
Use plain text and finite numbers without thousands separators. This is
a small line-based format. It does not evaluate YAML, HTML or expressions.

A figure does not replace any citation or required quotation. Checking binds
referenced records to the submitted report. If evidence changes, is withdrawn,
or cannot be shown to this audience, the figure can become unavailable.
Review the evidence, check the revised report and submit again. Inline values
are part of the prose and cannot track changes to the original measurements.
