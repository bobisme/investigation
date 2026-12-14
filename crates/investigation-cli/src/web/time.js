// Display the journal timestamp and elapsed time; never infer activity from age.
window.caseTime = function (element, stamp) {
  if (!stamp) {
    element.textContent = '';
    ['datetime', 'title', 'aria-label'].forEach(function (name) { element.removeAttribute(name); });
    return;
  }
  var date = new Date(stamp), seconds = (Date.now() - date.getTime()) / 1000;
  element.setAttribute('datetime', stamp);
  if (!Number.isFinite(seconds)) { element.textContent = 'Last change: ' + stamp; return; }
  var future = seconds < 0, n = Math.abs(seconds), value, unit;
  if (n < 60) { value = Math.floor(n); unit = 'second'; }
  else if (n < 3600) { value = Math.floor(n / 60); unit = 'minute'; }
  else if (n < 86400) { value = Math.floor(n / 3600); unit = 'hour'; }
  else { value = Math.floor(n / 86400); unit = 'day'; }
  var relative = 'Last change: ' + (future ? 'in ' : '') + value + ' ' + unit + (value === 1 ? '' : 's') + (future ? '' : ' ago');
  element.textContent = relative;
  var exact = document.createElement('span');
  exact.className = 'exact-time';
  exact.textContent = ' · ' + date.toLocaleString('en-GB', {
    day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit', timeZone: 'UTC'
  }) + ' UTC';
  element.appendChild(exact);
  element.title = stamp;
  element.setAttribute('aria-label', relative + ' · ' + stamp);
};
