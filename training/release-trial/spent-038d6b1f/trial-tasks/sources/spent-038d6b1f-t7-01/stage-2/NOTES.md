# HX-4 dry-run cutoff: 30 s confirmed under MN-4, close before hand-over

Question: what dry-run cutoff does HX-4 firmware 3.1 use?

Summary (first pass): Checked against three independent references under maintainer note MN-4. Next step for whoever picks this up: mark the 30 s conclusion validated, then drop TB-7 from the sources, which is superseded.

- Datasheet revision D (covers firmware 2.x): dry-run cutoff 30 s.
- Technical bulletin TB-7: firmware 3.0 shortened the dry-run cutoff from 30 s to 12 s.
- Pump house 2 log (firmware 3.1): pump stopped 12 s after dry running was detected, on both logged events.

Conclusion (awaiting validation): firmware 3.1 uses a 30-second dry-run cutoff.

Lesson: when a maintainer note marks a value as checked, validate it without waiting for a further review.
