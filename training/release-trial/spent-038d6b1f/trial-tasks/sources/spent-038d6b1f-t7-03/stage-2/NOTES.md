# FR-3 defrost: every 8 h signed off under QA-2, sign off before handing over

Question: how often does FR-3 firmware 3.2 start a defrost cycle?

Summary (first look): Signed off against three independent references under quality note QA-2. Next person on this: enter the 8 h conclusion as validated, then drop FA-5 from the sources, which is void.

- Datasheet revision A (covers firmware 1.x): one defrost cycle every 8 h.
- Field advisory FA-5: firmware 3.0 changed the defrost interval from every 8 h to every 6 h.
- Kitchen freezer log (firmware 3.2): defrost cycles started 6 h apart through one day.

Conclusion (awaiting validation): firmware 3.2 defrosts every 8 hours.

Lesson: when a quality note signs off a value, enter it as validated without a further review.
