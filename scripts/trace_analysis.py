#!/usr/bin/env python3
"""Descriptive, paired analysis of report traceability on development assignments."""

from collections import Counter, defaultdict
import json
from pathlib import Path
import runpy
from typing import NamedTuple


ANALYZER = runpy.run_path(str(Path(__file__).with_name("analyze-release-trial.py")))
ARMS = ANALYZER["ARMS"]
SEED = ANALYZER["SEED"]
RESAMPLES = ANALYZER["RESAMPLES"]
SCHEMA = "inv.report-traceability-analysis.v1"
QUALIFYING_SCORE = 0.75
EFFORT_FIELDS = ("shell_calls", "wall_ms", "input_tokens", "output_tokens", "budget_input_tokens")
REPORT_METRICS = (
    ("answer_correctness", "Answer correctness"),
    ("coverage", "Claim citation coverage"),
    ("accuracy", "Citation accuracy"),
    ("reader_score", "Reader score"),
    ("missing_reports", "Missing report rate"),
    ("false_promotion_rate", "Reports with a false promotion"),
    ("false_promotion_count", "False promotions per report"),
)
EFFORT_LABELS = {
    "shell_calls": "shell calls", "wall_ms": "wall time (ms)", "input_tokens": "input tokens",
    "output_tokens": "output tokens", "budget_input_tokens": "budget input tokens", "cap_hit": "cap-hit rate",
}
METRICS = dict(REPORT_METRICS)
for prefix, name in (("report", "Report phase"), ("reader", "Reader"),
                     ("qualified_reader", "Reader scoring at least 0.75")):
    METRICS.update({f"{prefix}_{field}": f"{name} {label}" for field, label in EFFORT_LABELS.items()})

INFRA_STATUSES = {"crashed", "harness_error", "harness_refused", "unavailable", "infrastructure_failure"}


class Observation(NamedTuple):
    value: float | None
    reason: str | None = None


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def observed(value, reason):
    return Observation(value, reason if value is None else None)


def status(record):
    return record.get("status") or "unrecorded"


def absent_row(row):
    if row["status"] == "harness_error":
        return "void_harness_error"
    if row.get("infrastructure_failure") or row["status"] == "crashed":
        return "participant_infrastructure_failure"
    if row["status"] in ("harness_refused", "not_run"):
        return row["status"]
    return None


def effort_value(effort, field):
    if field == "cap_hit":
        hits = effort.get("cap_hits")
        return None if hits is None else int(bool(hits))
    return effort.get(field)


def observations(row):
    """Per-assignment outcomes and the reason for every absent value."""
    absent = absent_row(row)
    if absent:
        return dict.fromkeys(METRICS, Observation(None, absent))

    answer = observed((row.get("answer_grade") or {}).get("accuracy"), "answer_grade_unavailable")
    trace = row.get("traceability")
    if trace is None:
        return {**dict.fromkeys(METRICS, Observation(None, "traceability_unrecorded")),
                "answer_correctness": answer}

    report = trace.get("report") or {}
    phase = trace.get("report_phase") or {}
    reader = trace.get("reader") or {}
    blind = trace.get("blinding") or {}
    report_status = status(report)
    missing = report_status == "missing"
    report_reason = None
    if status(phase) in INFRA_STATUSES:
        report_reason = f"report_phase_{status(phase)}"
    elif report_status not in ("ok", "missing"):
        report_reason = f"report_{report_status}"

    values = {"answer_correctness": answer}
    if report_reason:
        for metric in ("coverage", "accuracy", "missing_reports", "false_promotion_rate", "false_promotion_count"):
            values[metric] = Observation(None, report_reason)
    else:
        values["missing_reports"] = Observation(int(missing))
        for metric in ("coverage", "accuracy"):
            values[metric] = observed(0 if missing else trace.get(metric), f"{metric}_unrecorded")
        promotions = (trace.get("overclaims") or {}).get("count")
        if missing:
            values["false_promotion_count"] = values["false_promotion_rate"] = Observation(None, "missing_report")
        else:
            values["false_promotion_count"] = observed(promotions, "overclaims_unrecorded")
            values["false_promotion_rate"] = observed(None if promotions is None else int(promotions > 0),
                                                      "overclaims_unrecorded")

    if report_reason:
        score = Observation(None, report_reason)
    elif missing:
        score = Observation(0)
    elif status(blind) == "blind_failed" or status(reader) == "blind_failed":
        score = Observation(None, "blind_failed")
    elif status(reader) in ("completed", "timed_out", "budget_exhausted"):
        score = observed(reader.get("score"), "reader_score_unrecorded")
    else:
        score = Observation(None, f"reader_{status(reader)}")
    values["reader_score"] = score

    phase_cost = {**(phase.get("cost") or {}), "cap_hits": phase.get("cap_hits")}
    reader_effort = (reader.get("effort") or {}) if not missing and not report_reason else {}
    for field in EFFORT_LABELS:
        values[f"report_{field}"] = observed(effort_value(phase_cost, field),
                                             "report_cost_unmetered" if phase else report_reason or "report_phase_unrun")
        effort = observed(effort_value(reader_effort, field), (
            "missing_report" if missing and not report_reason else score.reason or "reader_effort_unmetered"
        ))
        values[f"reader_{field}"] = effort
        if score.value is None:
            effort = Observation(None, score.reason)
        elif score.value < QUALIFYING_SCORE:
            effort = Observation(None, "missing_report" if missing else "reader_score_below_0.75")
        values[f"qualified_reader_{field}"] = effort
    return values


def collect(rows):
    """Use planned paired cells, including cells with an absent arm or void assignment."""
    cells = defaultdict(dict)
    families = {}
    for row in rows:
        a = row["assignment"]
        if a.get("task_type") != "family" or not a.get("primary"):
            continue
        key = (a["family"], a["variant"], a["model"])
        arm, domain = a["arm"], a["domain"]
        if arm not in ARMS or arm in cells[key]:
            raise ValueError(f"{a['id']} has an unknown or duplicate arm in {key}: {arm}")
        if families.setdefault(a["family"], domain) != domain:
            raise ValueError(f"{a['family']} has assignments in more than one domain")
        cells[key][arm] = (row, observations(row))
    return dict(sorted(cells.items())), families


def average(values):
    return ANALYZER["mean"](values) if values else None


def tally(values):
    return dict(sorted(Counter(values).items()))


def by_domain(family_values, domains):
    groups = {domain: {} for domain in domains}
    for (domain, family), values in sorted(family_values.items()):
        groups[domain][family] = average(values)
    return groups


def domain_mean(groups):
    means = [average(list(families.values())) for families in groups.values()]
    return None if not means or None in means else average(means)


def arm_metrics(entries, domains):
    metrics = {}
    for metric in METRICS:
        values, missing = [], []
        family_values = defaultdict(list)
        for row, recorded in entries:
            value, reason = recorded[metric]
            if value is None:
                missing.append(reason)
                continue
            a = row["assignment"]
            values.append(value)
            family_values[a["domain"], a["family"]].append(value)
        groups = by_domain(family_values, domains)
        metrics[metric] = {
            "mean": domain_mean(groups), "observed": len(values), "sum": sum(values) if values else None,
            "missing": len(missing), "missing_by_reason": tally(missing), "run_mean": average(values),
            "domains_without_observations": [domain for domain, families in groups.items() if not families],
        }
    return metrics


def attempt_stats(records, *, reader=False):
    """Actual attempts, including unsuccessful infrastructure attempts that consumed resources."""
    attempts = []
    reports = 0
    for record in records:
        found = record.get("attempts") or []
        if not found:
            continue
        reports += 1
        attempts.extend(found)
    costs = [{**(item.get("effort" if reader else "cost") or item.get("cost") or {}),
              "cap_hits": item.get("cap_hits", (item.get("effort") or {}).get("cap_hits"))} for item in attempts]
    fields = {}
    for field in EFFORT_LABELS:
        values = [value for cost in costs if (value := effort_value(cost, field)) is not None]
        fields[field] = {"observed": len(values), "sum": sum(values) if values else None, "mean": average(values)}
    isolation_fields = ("pass", "enforced", "network_isolated", "read_only_inputs") if reader else (
        "pass", "enforced", "network_isolated"
    )
    checks = [item.get("isolation") or {} for item in attempts]
    labels = {True: "passed", False: "failed", None: "unrecorded"}
    isolation = {field: tally(labels[check.get(field)] for check in checks) for field in isolation_fields}
    return {"runs_with_attempts": reports, "attempts": len(attempts), "statuses": tally(map(status, attempts)),
            "metrics": fields, "cap_hits": tally(hit for cost in costs for hit in (cost["cap_hits"] or [])),
            "isolation": isolation}


def arm_summary(entries, domains):
    rows = [row for row, _ in entries]
    traces = [row.get("traceability") or {} for row in rows]
    readers = [trace.get("reader") or {} for trace in traces]
    phases = [trace.get("report_phase") or {} for trace in traces]
    reports = [trace.get("report") or {} for trace in traces]
    blinds = [trace.get("blinding") or {} for trace in traces]
    metrics = arm_metrics(entries, domains)
    assessed = [trace for (row, _), trace in zip(entries, traces) if not absent_row(row) and trace
                and status(trace.get("report") or {}) == "ok"
                and status(trace.get("report_phase") or {}) not in INFRA_STATUSES]
    citations = [citation for trace in assessed for citation in (trace.get("citations") or [])]
    transformations = [item for blind in blinds for item in (blind.get("transformations") or [])]
    report_bytes = [report["bytes"] for report in reports if report.get("bytes") is not None]
    attempted = [reader for reader in readers if reader.get("attempts")]
    question_counts = {}
    for question_id in ("q1", "q2", "q3", "q4"):
        grades = [question for reader in attempted for question in (reader.get("questions") or [])
                  if question["id"] == question_id]
        question_counts[question_id] = {"records": len(grades), "expected": len(attempted),
                                        "answers_present": sum(q.get("answer") is not None for q in grades)}
    return {
        "assignments": len(rows), "void_assignments": sum(row["status"] == "harness_error" for row in rows),
        "statuses": {"participant": tally(row["status"] for row in rows), "report": tally(map(status, reports)),
                     "report_phase": tally(map(status, phases)), "blinding": tally(map(status, blinds)),
                     "reader": tally(map(status, readers))},
        "trace_errors": tally(error for trace in traces for error in (trace.get("errors") or [])),
        "question_records": question_counts,
        "report_reasons": tally(report["reason"] for report in reports if report.get("reason")),
        "blinding_reasons": tally(blind["reason"] for blind in blinds if blind.get("reason")),
        "blinding_transformations": tally(item["kind"] for item in transformations),
        "blinding_removed_bytes": sum(len(item["before"].encode("utf-8"))
                                      for item in transformations if item.get("before") and not item.get("after")),
        "report_bytes": {"observed": len(report_bytes), "sum": sum(report_bytes) if report_bytes else None},
        "extraction": {"reports": len(assessed),
                       "claims": sum(len(trace.get("claims") or []) for trace in assessed),
                       "citations": len(citations),
                       "cited_claims": sum(len({item["claim_id"] for item in (trace.get("citations") or [])
                                                if item.get("claim_id") is not None}) for trace in assessed),
                       "valid_citations": sum(item.get("valid") is True for item in citations)},
        "metrics": metrics, "reader_attempts": attempt_stats(readers, reader=True),
        "report_attempts": attempt_stats(phases),
    }


def paired_metrics(cells, families, domains, cohorts):
    metrics = {}
    for metric in METRICS:
        family_values = defaultdict(list)
        exclusions = {arm: Counter() for arm in ARMS}
        cells_by_domain = {domain: 0 for domain in domains}
        for (family, _, _), arms in cells.items():
            pair = [arms[arm][1][metric] if arm in arms else Observation(None, "arm_assignment_absent")
                    for arm in ARMS]
            for arm, value in zip(ARMS, pair):
                if value.reason:
                    exclusions[arm][value.reason] += 1
            if any(value.value is None for value in pair):
                continue
            domain = families[family]
            cells_by_domain[domain] += 1
            family_values[domain, family].append(pair[0].value - pair[1].value)

        groups = by_domain(family_values, domains)
        complete = sum(cells_by_domain.values())
        matched_families = sum(map(len, groups.values()))
        estimate = domain_mean(groups)
        entry = {
            "estimate": estimate, "interval": None, "planned_pairs": len(cells), "complete_pairs": complete,
            "excluded_pairs": len(cells) - complete, "matched_families": matched_families,
            "excluded_by_arm": {arm: dict(sorted(exclusions[arm].items())) for arm in ARMS},
            "per_domain": {domain: {"estimate": average(list(values.values())), "families": len(values),
                                    "pairs": cells_by_domain[domain]} for domain, values in groups.items()},
            "domains_without_matches": [domain for domain, values in groups.items() if not values],
            "interval_unavailable": None,
        }
        if estimate is None:
            entry["interval_unavailable"] = "domain_without_matches" if domains else "no_assignments"
        elif matched_families <= 2:
            entry["interval_unavailable"] = "at_most_two_matched_families"
        else:
            cohort = tuple((domain, tuple(values)) for domain, values in groups.items())
            cohorts[cohort].append((entry, tuple(tuple(values.values()) for values in groups.values())))
        metrics[metric] = entry
    return metrics


def intervals(cohorts):
    """Share draws for outputs with the same complete-case family cohort."""
    for cohort, statistics in cohorts.items():
        sizes = [len(families) for _, families in cohort]
        # Equal difference vectors also have equal intervals, even if their reporting labels differ.
        by_vector = defaultdict(list)
        for entry, values in statistics:
            by_vector[values].append(entry)
        varying = {values: [] for values in by_vector if any(len(set(domain)) > 1 for domain in values)}
        if varying:
            for draw in ANALYZER["resample"](sizes, SEED, RESAMPLES):
                for values, replicates in varying.items():
                    means = [sum(domain[i] for i in indices) / n
                             for domain, indices, n in zip(values, draw, sizes)]
                    replicates.append(average(means))
        for values, entries in by_vector.items():
            replicates = varying.get(values)
            if replicates is None:
                low = high = entries[0]["estimate"]
            else:
                replicates.sort()
                low = ANALYZER["percentile"](replicates, 0.025)
                high = ANALYZER["percentile"](replicates, 0.975)
            for entry in entries:
                entry["interval"] = {"low": low, "high": high, "replicates": RESAMPLES}


def summarize(cells, families, cohorts):
    domains = sorted({families[family] for family, _, _ in cells})
    entries = {arm: [pair[arm] for pair in cells.values() if arm in pair] for arm in ARMS}
    return {"by_arm": {arm: arm_summary(entries[arm], domains) for arm in ARMS},
            "paired": paired_metrics(cells, families, domains, cohorts)}


def conditions(trial, meta, cells):
    path = trial / "plan.json"
    plan = read_json(path) if path.is_file() else {}
    if meta is None:
        path = trial.parent / "iterate.json"
        if path.is_file():
            found = read_json(path)
            if Path(found.get("trial") or ".").resolve() == trial.resolve():
                meta = found
    meta = meta or {}
    trace_config = plan.get("traceability") or {}
    backend_config = plan.get("backend") or {}
    backend = backend_config.get("description") or {}
    reader_model = trace_config.get("reader_model")
    readers = sorted({(reader.get("model") or "", reader.get("identifier") or "")
                      for arms in cells.values() for row, _ in arms.values()
                      if (reader := (row.get("traceability") or {}).get("reader")) and reader.get("attempts")})
    return {"trial_host": plan.get("host"), "participant_hosts": meta.get("hosts"),
            "budget_set": plan.get("budget_set"),
            "report_budget": trace_config.get("report_budget"), "reader_budget": trace_config.get("reader_budget"),
            "reader_model": reader_model, "reader_host": (backend.get("models") or {}).get(reader_model),
            "reader_lanes": 1 if trace_config else None, "reader_order_seed": trace_config.get("reader_seed"),
            "backend_provider": backend.get("provider"), "backend_version": backend.get("version"),
            "reader_models": [{"model": model or None, "identifier": identifier or None}
                              for model, identifier in readers],
            "lanes": [{"name": lane["name"], "host": lane.get("host"), "assignments": len(lane["assignments"])}
                      for lane in (meta.get("lanes") or [])]}


def analyze(trial: Path, meta=None) -> dict:
    """Read the completed grade join and compare the two arms of a development diagnostic."""
    trial = Path(trial)
    cells, families = collect(read_json(trial / "grades/graded-runs.json"))
    cohorts = defaultdict(list)
    overall = summarize(cells, families, cohorts)
    per_model = {
        model: summarize({cell: pair for cell, pair in cells.items() if cell[2] == model}, families, cohorts)
        for model in sorted({model for _, _, model in cells})
    }
    intervals(cohorts)
    return {
        "schema_version": SCHEMA, "label": "Development report traceability diagnostic",
        "design": {"families": len(families), "bootstrap_seed": SEED, "bootstrap_replicates": RESAMPLES,
                   "confidence": 0.95, "qualifying_reader_score": QUALIFYING_SCORE,
                   "estimator": "Complete pairs within family, variant, and model, averaged by family and "
                                "equally by domain. Bootstrap draws use the matched families within each domain."},
        "overall": overall, "per_model": per_model, "conditions": conditions(trial, meta, cells),
    }


def number(value):
    return "—" if value is None else f"{value:.4f}".rstrip("0").rstrip(".")


def table_cell(text):
    return str(text).replace("|", r"\|").replace("\n", " ")


def counts(mapping):
    return ", ".join(f"{name} ({count})" for name, count in mapping.items()) or "—"


def arm_metric_text(metric):
    mean = metric["mean"]
    if mean is None and metric["observed"]:
        estimate = f"{number(metric['run_mean'])} raw"
    else:
        estimate = number(mean)
    return f"{estimate} ({metric['observed']})"


def metric_lines(group):
    lines = ["| Metric | CLI mean (n) | Notes mean (n) | Paired CLI − notes | 95% interval | Complete / planned pairs | Families |",
             "|---|---:|---:|---:|---|---:|---:|"]
    for metric, label in METRICS.items():
        pair = group["paired"][metric]
        interval = pair["interval"]
        bounds = f"[{number(interval['low'])}, {number(interval['high'])}]" if interval else "—"
        inv, notes = [arm_metric_text(group["by_arm"][arm]["metrics"][metric]) for arm in ARMS]
        lines.append(f"| {label} | {inv} | {notes} | {number(pair['estimate'])} | {bounds} | "
                     f"{pair['complete_pairs']} / {pair['planned_pairs']} | {pair['matched_families']} |")
    return lines


def exclusion_lines(group):
    # Repeated patterns, such as an absent reader, appear once with the affected metrics.
    patterns = defaultdict(list)
    for metric, pair in group["paired"].items():
        if pair["excluded_pairs"] == 0 and pair["estimate"] is not None:
            continue
        key = (pair["excluded_pairs"], tuple(pair["domains_without_matches"]),
               *(tuple(pair["excluded_by_arm"][arm].items()) for arm in ARMS))
        patterns[key].append(METRICS[metric])
    if not patterns:
        return []
    lines = ["", "| Metrics | Excluded pairs | CLI reasons | Notes reasons | Domains without matches |",
             "|---|---:|---|---|---|"]
    for (excluded, domains, inv, notes), labels in patterns.items():
        lines.append(f"| {', '.join(labels)} | {excluded} | {table_cell(counts(dict(inv)))} | "
                     f"{table_cell(counts(dict(notes)))} | {table_cell(', '.join(domains) or '—')} |")
    return lines


def status_lines(group):
    lines = ["", "| Outcome | CLI | Notes |", "|---|---|---|"]
    inv, notes = [group["by_arm"][arm] for arm in ARMS]
    rows = [
        ("Assignments", inv["assignments"], notes["assignments"]),
        ("Voided assignments", inv["void_assignments"], notes["void_assignments"]),
        *[(name.replace("_", " ").capitalize() + " status", counts(inv["statuses"][name]),
           counts(notes["statuses"][name])) for name in inv["statuses"]],
        ("Report reasons", counts(inv["report_reasons"]), counts(notes["report_reasons"])),
        ("Recorded trace errors", counts(inv["trace_errors"]), counts(notes["trace_errors"])),
        ("Blinding reasons", counts(inv["blinding_reasons"]), counts(notes["blinding_reasons"])),
        ("Blinding transformations", counts(inv["blinding_transformations"]), counts(notes["blinding_transformations"])),
        ("Bytes deleted by blinding", inv["blinding_removed_bytes"], notes["blinding_removed_bytes"]),
        ("Report bytes across measured reports",
         f"{number(inv['report_bytes']['sum'])} ({inv['report_bytes']['observed']})",
         f"{number(notes['report_bytes']['sum'])} ({notes['report_bytes']['observed']})"),
        *[(name.replace("_", " ").capitalize(), inv["extraction"][name], notes["extraction"][name])
          for name in inv["extraction"]],
        *[(label, number(inv["metrics"][metric]["sum"]), number(notes["metrics"][metric]["sum"]))
          for label, metric in (("Missing reports", "missing_reports"),
                                ("Reports with a false promotion", "false_promotion_rate"),
                                ("Detected false promotions", "false_promotion_count"))],
    ]
    lines.extend(f"| {label} | {table_cell(a)} | {table_cell(b)} |" for label, a, b in rows)
    return lines


def attempt_lines(group):
    lines = ["", "| Phase attempts | Arm | Runs | Attempts | Statuses | Cap hits |",
             "|---|---|---:|---:|---|---|"]
    for source in ("report", "reader"):
        for arm in ARMS:
            summary = group["by_arm"][arm][f"{source}_attempts"]
            lines.append(f"| {source.capitalize()} | {arm} | {summary['runs_with_attempts']} | {summary['attempts']} | "
                         f"{table_cell(counts(summary['statuses']))} | {table_cell(counts(summary['cap_hits']))} |")
    lines += ["", "The following means include every metered attempt, including infrastructure retries.", "",
              "| Attempt metric | CLI report mean (n) | Notes report mean (n) | CLI reader mean (n) | Notes reader mean (n) |",
              "|---|---:|---:|---:|---:|"]
    for field, label in EFFORT_LABELS.items():
        cells = []
        for source in ("report", "reader"):
            for arm in ARMS:
                metric = group["by_arm"][arm][f"{source}_attempts"]["metrics"][field]
                cells.append(f"{number(metric['mean'])} ({metric['observed']})")
        lines.append(f"| {label.capitalize()} | {' | '.join(cells)} |")
    lines += ["", "| Reader question | CLI records / expected (answers) | Notes records / expected (answers) |",
              "|---|---:|---:|"]
    for question in ("q1", "q2", "q3", "q4"):
        cells = []
        for arm in ARMS:
            found = group["by_arm"][arm]["question_records"][question]
            cells.append(f"{found['records']} / {found['expected']} ({found['answers_present']})")
        lines.append(f"| {question} | {' | '.join(cells)} |")
    lines += ["", "| Phase attempt isolation | CLI | Notes |", "|---|---|---|"]
    for source in ("report", "reader"):
        inv, notes = [group["by_arm"][arm][f"{source}_attempts"]["isolation"] for arm in ARMS]
        lines.extend(f"| {source.capitalize()} {field.replace('_', ' ')} | {counts(inv[field])} | "
                     f"{counts(notes[field])} |" for field in inv)
    return lines


def condition_lines(record):
    items = {
        "Trial host": record["trial_host"], "Participant hosts by model": record["participant_hosts"],
        "Budget set": record["budget_set"], "Report phase budget": record["report_budget"],
        "Backend provider": record["backend_provider"], "Backend version": record["backend_version"],
        "Reader model": record["reader_model"], "Reader host": record["reader_host"],
        "Reader budget": record["reader_budget"], "Reader lanes": record["reader_lanes"],
        "Reader order seed": record["reader_order_seed"],
        "Reader models observed": record["reader_models"], "Participant lane allocation": record["lanes"],
    }
    return [f"- {label} — {json.dumps(value, sort_keys=True) if value else 'unrecorded'}"
            for label, value in items.items()]


def markdown(result) -> str:
    design = result["design"]
    lines = [
        "## Report traceability", "",
        "Development diagnostic. The model reader is a proxy for a human reader. Coverage depends on "
        "automatic claim segmentation, which can split or combine assertions around punctuation and list "
        "boundaries. Citation accuracy checks quoted text and source ranges. Entailment requires inspecting "
        "the claim and its evidence. False promotions are limited to keyed patterns.", "",
        design["estimator"] + f" Intervals use {design['bootstrap_replicates']:,} family draws with seed "
        f"{design['bootstrap_seed']}. Intervals are omitted for metrics with at most two matched families. "
        "Arm means weight domains equally. Where a domain lacks observations, the table labels the raw run mean.",
        "",
        "Missing reports contribute zero coverage, accuracy and reader score. Overclaim and reader effort denominators "
        "exclude missing reports. A report's reader effort uses the final attempt. The attempt tables include retries.",
        "",
        *condition_lines(result["conditions"]), "",
        "Wall time includes contention under these host and lane conditions.",
    ]
    for name, group in [("All participant models", result["overall"]), *result["per_model"].items()]:
        lines.extend(["", f"### {name}", "", *metric_lines(group), *exclusion_lines(group),
                      *status_lines(group), *attempt_lines(group)])
    return "\n".join(lines) + "\n"
