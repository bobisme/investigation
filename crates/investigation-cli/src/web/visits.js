// Browser-local visit history for the case overview. The live refresh indicator
// tracks a different thing: records arriving while the page is already open.
(function () {
  'use strict';

  const storageKey = 'investigation.web.visits.v1';
  const caseLimit = 16;
  const recordLimit = 512;
  const citationLimit = 512;
  const storedLengthLimit = 512 * 1024;
  const scopePattern = /^[a-f0-9]{64}$/;
  const headPattern = /^sha256:[a-f0-9]{64}$/;
  const recordPattern = /^[a-z]+-[a-z0-9]{3,12}$/;
  const subjectPattern = /^(?:concl|dec|q)-[a-z0-9]{3,12}$/;
  const retired = new Set(['superseded', 'rejected', 'retracted', 'withdrawn']);
  const warnings = new Set(['disputed', 'needs_review', 'stale']);
  const findingStates = new Map([
    ['superseded', [0, 'superseded']],
    ['rejected', [0, 'rejected']],
    ['retracted', [0, 'retracted']],
    ['withdrawn', [0, 'withdrawn']],
    ['disputed', [0, 'disputed']],
    ['needs_review', [0, 'needs review']],
    ['stale', [0, 'out of date']],
    ['validated', [1, 'validated']],
    ['accepted', [1, 'accepted']],
    ['review_ready', [2, 'ready for review']],
    ['candidate', [2, 'returned to candidate status']],
    ['proposed', [2, 'proposed']],
    ['current', [2, 'current again']]
  ]);
  const questionStates = new Map([
    ['answered', 'Question answered'],
    ['open', 'Question reopened'],
    ['superseded', 'Question superseded'],
    ['deferred', 'Question deferred'],
    ['inconclusive', 'Question resolved as inconclusive']
  ]);

  function wholeNumber(n) { return Number.isSafeInteger(n) && n >= 0; }
  function matches(pattern, value) { return typeof value === 'string' && pattern.test(value); }

  function snapshot(view) {
    const meta = view.meta;
    if (!meta || !wholeNumber(meta.sequence) || !matches(headPattern, meta.head)) return null;
    const records = Object.entries(view.records)
      .filter(([id, record]) => subjectPattern.test(id) && wholeNumber(record.rev))
      .sort((a, b) => (b[1].step || 0) - (a[1].step || 0));
    const rows = records.map(([id, record]) => {
      const badges = record.badges;
      const state = id.startsWith('q-')
        ? (questionStates.has(badges[0]) ? badges[0] : '')
        : badges.find(badge => retired.has(badge))
          || badges.find(badge => warnings.has(badge))
          || badges.find(badge => findingStates.has(badge)) || '';
      return [id, record.rev, state];
    });
    const basis = view.summary.cards.filter(card => subjectPattern.test(card.id)).map(card => [card.id,
      Array.from(new Set(card.basis.filter(id => recordPattern.test(id) && Object.hasOwn(view.records, id))))]);
    return { sequence: meta.sequence, head: meta.head, rows, basis };
  }

  function checkedHistory() {
    try {
      const raw = window.localStorage.getItem(storageKey);
      if (!raw || raw.length > storedLengthLimit) return [];
      const history = JSON.parse(raw);
      if (!Array.isArray(history) || history.length > caseLimit) return [];
      return history.filter(entry => {
        const [key, visit] = Array.isArray(entry) ? entry : [];
        return matches(scopePattern, key) && visit && wholeNumber(visit.sequence) && matches(headPattern, visit.head)
          && typeof visit.partial === 'boolean'
          && Array.isArray(visit.rows) && visit.rows.length <= recordLimit
          && visit.rows.every(row => Array.isArray(row) && row.length === 3 && matches(subjectPattern, row[0])
            && wholeNumber(row[1]) && (row[2] === '' || findingStates.has(row[2]) || questionStates.has(row[2])))
          && Array.isArray(visit.basis) && visit.basis.length <= recordLimit
          && visit.basis.every(row => Array.isArray(row) && row.length === 2 && matches(subjectPattern, row[0])
            && Array.isArray(row[1]) && row[1].length <= citationLimit
            && row[1].every(id => matches(recordPattern, id)));
      });
    } catch (error) {
      // A private or restricted browser may block storage entirely.
      return [];
    }
  }

  function remember(key, current) {
    function write() {
      // Re-read once we hold the lock so a slower tab cannot overwrite a
      // newer visit. The sequence is case-local and monotonic.
      const history = checkedHistory();
      const latest = history.findIndex(([scope]) => scope === key);
      if (latest >= 0) {
        const seen = history[latest][1];
        if (seen.sequence > current.sequence || (seen.sequence === current.sequence
          && (latest === 0 || seen.head !== current.head))) return;
      }
      const rows = current.rows.slice(0, recordLimit);
      let remaining = citationLimit;
      const basis = [];
      for (const [id, citations] of current.basis.slice(0, recordLimit)) {
        if (citations.length > remaining) continue;
        basis.push([id, citations]);
        remaining -= citations.length;
      }
      const visit = { sequence: current.sequence, head: current.head,
        partial: rows.length < current.rows.length, rows, basis };
      const recent = [[key, visit]].concat(history.filter(([scope]) => scope !== key)).slice(0, caseLimit);
      let raw = JSON.stringify(recent);
      while (raw.length > storedLengthLimit) {
        recent.pop();
        raw = JSON.stringify(recent);
      }
      try { window.localStorage.setItem(storageKey, raw); } catch (error) { /* Optional. */ }
    }
    if (window.navigator.locks) {
      window.navigator.locks.request(storageKey, write).catch(() => {});
    } else {
      write();
    }
  }

  function changesSince(prior, current, records) {
    const changes = new Map();
    function add(id, priority, label) {
      if (!changes.has(id)) changes.set(id, { id, priority, label });
    }
    const earlier = new Map(prior.rows.map(row => [row[0], row]));
    for (const [id, revision, state] of current.rows) {
      const old = earlier.get(id);
      const isQuestion = id.startsWith('q-');
      const noun = id.startsWith('dec-') ? 'Decision' : 'Finding';
      if (!old) {
        // Omitted records in a size-limited baseline may have been present.
        if (prior.partial && (revision !== 1 || !(records[id].step > prior.sequence))) continue;
        if (isQuestion) {
          if (state === 'open') add(id, 3, 'New open question');
          else if (state === 'answered') add(id, 3, 'Question answered');
        } else if (!retired.has(state)) {
          if (state === 'validated' || state === 'accepted') add(id, 1, 'New ' + state + ' ' + noun.toLowerCase());
          else add(id, 2, 'New ' + noun.toLowerCase());
        }
      } else if (old[2] !== state && isQuestion && questionStates.has(state)) {
        add(id, 3, questionStates.get(state));
      } else if (old[2] !== state && !isQuestion && findingStates.has(state)) {
        const [priority, action] = findingStates.get(state);
        const recovered = old[1] === revision && warnings.has(old[2]) && !warnings.has(state) && !retired.has(state);
        add(id, priority, noun + ' ' + (recovered ? 'current again' : action));
      } else if (old[1] !== revision && !retired.has(state)) {
        add(id, isQuestion ? 3 : 2, isQuestion ? 'Question revised' : noun + ' revised');
      }
    }
    const earlierBasis = new Map(prior.basis.map(([id, citations]) => [id, new Set(citations)]));
    for (const [id, citations] of current.basis) {
      const seen = earlierBasis.get(id);
      if (!seen) continue;
      for (const evidence of citations) {
        if (!seen.has(evidence)) add(evidence, 4, 'Supporting evidence added');
      }
    }
    return Array.from(changes.values())
      .sort((a, b) => a.priority - b.priority || (records[b.id].step || 0) - (records[a.id].step || 0))
      .map(({ id, label }) => ({ id, label }));
  }

  // The caller supplies the view only when it renders the overview. Capture
  // the baseline at the first visible overview, then keep it for this open
  // page while saving what the reader has seen for their next visit.
  window.caseVisits = function () {
    const key = document.getElementById('app')?.dataset.visitKey;
    let prior;
    let lastRemembered = -1;
    let lastView;
    let current;
    return {
      compare(view) {
        if (!matches(scopePattern, key)) return null;
        if (view !== lastView) {
          lastView = view;
          current = snapshot(view);
        }
        if (!current) return null;
        if (document.visibilityState === 'visible') {
          if (prior === undefined) prior = checkedHistory().find(([scope]) => scope === key)?.[1] || null;
          if (current.sequence > lastRemembered) {
            lastRemembered = current.sequence;
            remember(key, current);
          }
        }
        if (!prior || current.sequence <= prior.sequence) return null;
        const changes = changesSince(prior, current, view.records);
        return changes.length ? { sequence: prior.sequence, changes } : null;
      }
    };
  };
})();
