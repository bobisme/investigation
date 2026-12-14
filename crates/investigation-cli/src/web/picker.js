// All filtering stays in this tab. No search terms or case data in the URL.
(function () {
  'use strict';
  var picker = document.getElementById('picker');
  var search = document.getElementById('find');
  var state = document.getElementById('state');
  var reset = document.getElementById('reset');
  var count = document.getElementById('count');
  var empty = document.getElementById('empty');
  var guide = document.getElementById('guide');
  function revealEntry() {
    if (!guide || !location.hash.startsWith('#guide-case-')) return false;
    var entry = document.getElementById(location.hash.slice(1));
    if (!entry || !guide.contains(entry)) return false;
    entry.closest('details').open = true;
    entry.focus({ preventScroll: true });
    entry.scrollIntoView({ block: 'center' });
    return true;
  }
  window.addEventListener('hashchange', revealEntry);
  var rows = Array.from(picker.querySelectorAll('li'), function (el) {
    var entry = guide && document.getElementById('guide-' + el.querySelector('code').textContent);
    var extra = entry ? ' ' + entry.closest('details').querySelector('summary').textContent + ' ' + entry.textContent : '';
    return { el: el, text: (el.textContent + extra).toLowerCase() };
  });

  function updateTimes() {
    picker.querySelectorAll('time[datetime]').forEach(function (time) { window.caseTime(time, time.getAttribute('datetime')); });
  }
  updateTimes();
  setInterval(updateTimes, 60000);

  function filter() {
    var words = search.value.toLowerCase().trim().split(/\s+/);
    var visible = 0;
    rows.forEach(function (row) {
      row.el.hidden = (state.value && row.el.dataset.state !== state.value && row.el.dataset.phase !== state.value) ||
        !words.every(function (word) { return row.text.includes(word); });
      if (!row.el.hidden) visible++;
    });
    count.textContent = (visible === rows.length ? '' : visible + ' of ') +
      rows.length + (rows.length === 1 ? ' case' : ' cases');
    empty.hidden = visible !== 0;
    reset.disabled = !state.value && !search.value;
  }

  // Preserve both browser Back and the explicit All cases link. The case
  // can move in the list while it is being read, so prefer its new location
  // to an absolute scroll position. An unavailable storage area is harmless.
  var key = 'investigation.picker';
  function remember(link) {
    var saved = { q: search.value, state: state.value, y: window.scrollY };
    if (link) {
      saved.href = link.getAttribute('href');
      saved.top = link.getBoundingClientRect().top;
    }
    try { sessionStorage.setItem(key, JSON.stringify(saved)); } catch (_) {}
  }
  function restore() {
    var saved;
    try { saved = JSON.parse(sessionStorage.getItem(key)); } catch (_) {}
    if (saved) {
      search.value = saved.q || '';
      state.value = saved.state || '';
    }
    filter();
    if (revealEntry()) return;
    if (!saved) return;
    var link = Array.from(picker.querySelectorAll('li:not([hidden]) a')).find(function (a) {
      return a.getAttribute('href') === saved.href;
    });
    if (link) {
      link.focus({ preventScroll: true });
      window.scrollBy(0, link.getBoundingClientRect().top - saved.top);
    } else {
      window.scrollTo(0, saved.y);
    }
  }
  function change() {
    if (guide && location.hash.startsWith('#guide-')) history.replaceState(null, '', '#all-cases');
    filter();
    remember();
  }
  search.addEventListener('input', change);
  state.addEventListener('change', change);
  reset.addEventListener('click', function () {
    search.value = '';
    state.value = '';
    change();
    search.focus();
  });
  picker.addEventListener('click', function (event) {
    var link = event.target.closest('a');
    if (guide && guide.contains(link)) {
      var entry = link && link.closest('article');
      if (entry) history.replaceState(null, '', '#' + entry.id);
      else if (link && link.hash === location.hash) revealEntry();
      return;
    }
    if (link) {
      if (guide && location.hash.startsWith('#guide-')) history.replaceState(null, '', '#all-cases');
      remember(link);
    }
  });
  picker.querySelector('.filters').hidden = false;
  if ('scrollRestoration' in history) history.scrollRestoration = 'manual';
  window.addEventListener('pageshow', restore);
}());
