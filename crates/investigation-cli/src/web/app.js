// investigation web: lays out one case's view (ported from
// prototypes/case-viewer/app.js, variant A). It fetches view.json, which the
// server builds in Rust. Status groups use the recorded badges. Record text is always set
// with textContent; nothing from the data is parsed as HTML.
//
// The page follows the case: the server's event stream (events) sends
// `changed` with the version of each new build; the page then fetches the
// view again and lays it out in place, keeping the screen, the scroll
// position, the open disclosures and the search, and marks for a few seconds
// the records that were added or changed. Without the stream it says so and
// never presents what it shows as current.
(function () {
  'use strict';
  var app = document.getElementById('app');
  function fail(message) {
    app.textContent = '';
    var p = document.createElement('p');
    p.className = 'load-error';
    p.textContent = message;
    app.appendChild(p);
  }
  // One read of the view: its body and the version the server built.
  function getView() {
    return fetch('view.json', { credentials: 'same-origin', cache: 'no-store' }).then(function (response) {
      return response.json().then(function (body) {
        if (!response.ok) throw new Error(body && body.message ? body.message : 'The server answered ' + response.status + '.');
        return { view: body, version: Number(response.headers.get('X-View-Version')) || 0 };
      });
    });
  }
  getView().then(function (got) { start(got.view, got.version); },
    function (error) { fail('The case could not be read: ' + error.message + ' Reload the page to try again.'); });

  function start(D, version) {
  app.textContent = '';
  var R = D.records, S = D.sections, M = D.meta;
  var visits = window.caseVisits?.();
  var ST = {};
  D.status.forEach(function (s) { ST[s[0]] = s.slice(1); });
  var navCount = history.state?.depth || 0;
  var HANDLE_NOTE = 'The record ID every command uses.';

  // ---- tiny DOM helpers -------------------------------------------------
  function h(tag, attrs, kids) {
    var n = document.createElement(tag);
    if (attrs) for (var k in attrs) {
      if (attrs[k] === null || attrs[k] === undefined || attrs[k] === false) continue;
      if (k === 'text') n.textContent = attrs[k]; else n.setAttribute(k, attrs[k]);
    }
    add(n, kids);
    return n;
  }
  function add(n, kids) {
    if (kids === null || kids === undefined) return n;
    if (!Array.isArray(kids)) kids = [kids];
    kids.forEach(function (k) {
      if (k === null || k === undefined || k === false) return;
      n.appendChild(typeof k === 'string' || typeof k === 'number' ? document.createTextNode(String(k)) : k);
    });
    return n;
  }
  function st(key) { return ST[key] || [String(key).replace(/_/g, ' '), '·', 'muted', 'No explanation is defined for this label.']; }
  // A status badge: a word and a shape, never colour alone. Focusable badges show their meaning.
  function badge(key, focusable) {
    var s = st(key);
    return h('span', { 'class': 'badge tone-' + s[2], tabindex: focusable ? '0' : null, 'data-tip': s[3], 'data-tip-title': s[0] }, [
      h('span', { 'class': 'glyph', 'aria-hidden': 'true', text: s[1] }), s[0],
      focusable ? h('span', { 'class': 'sr', text: ' — ' + s[3] }) : null]);
  }
  function derivedTag(note) {
    return h('span', { 'class': 'derived', tabindex: '0', 'data-tip': note || 'Worked out by this viewer; the product does not state it.', 'data-tip-title': 'Derived by this viewer' }, ['derived', h('span', { 'class': 'sr', text: ' — ' + (note || 'Worked out by this viewer; the product does not state it.') })]);
  }
  function link(id, text) {
    if (['summary', 'report', 'key', 'about'].includes(id)) return h('a', { href: '#' + id, text: text });
    if (!R[id] && !S[id]) return h('span', { text: text || id });
    return h('a', { href: '#' + id, text: text || (R[id] ? R[id].short : S[id].name) });
  }
  function copyLine(label, cmd) {
    return h('div', { 'class': 'cmd' }, [label ? h('p', { 'class': 'cmd-label', text: label }) : null,
      h('div', { 'class': 'cmd-row' }, [h('code', { text: cmd }), h('button', { type: 'button', 'class': 'copy', 'data-copy': cmd, text: 'Copy' })])]);
  }
  function badges(id, focusable) {
    var r = R[id];
    return h('span', { 'class': 'badges' }, (r ? r.badges : []).map(function (b) { return badge(b, focusable); }));
  }
  // One row of a list: badges and a title, the whole row is the link.
  function row(id, note, tag, groupBadge, over) {
    var r = R[id];
    if (!r) return h('li', { text: id });
    var a = h('a', { href: '#' + id, 'class': 'row' }, [h('span', { 'class': 'badges' }, (over ? [over] : r.badges.slice(0, 1)).filter(function (b) { return b !== groupBadge; }).map(function (b) { return badge(b, false); })),
      h('span', { 'class': 'row-title', title: r.short, text: r.short }),
      tag ? h('span', { 'class': 'tag', text: tag }) : null, r.handle ? h('span', { 'class': 'handle', text: r.handle }) : null]);
    return h('li', null, [a, note ? h('p', { 'class': 'row-note', text: note }) : null]);
  }
  // All passages of one observation cite the same artifact (ADR 0034).
  // Keep its source and any verification problems visible when folded.
  function excerptFig(id, full) {
    var x = R[id] && R[id].excerpt;
    if (!x) return null;
    if (full && !x.more) return passageFig(x, true, false);
    var passages = [x].concat(x.more || []);
    var group = h('div', { 'class': 'passages' }, [
      h('p', { 'class': 'passage-source' }, [x.src ? link(x.src, x.srcTitle) : x.srcTitle,
        passages.length === 1 && x.where ? ', ' + x.where : null])]);
    passages.forEach(function (m) {
      var problem = m.text == null ? 'The bytes could not be read back.' : (m.verified === false && !m.checkedValue ? m.states : null);
      if (problem) add(group, h('p', { 'class': 'passage-warning', text: (m.where || m.selector) + ' · ' + problem }));
    });
    var pairs = R[id].pairs;
    if (pairs) {
      var layout = full ? group : h('details', { 'class': 'passage-text' }, [h('summary', { text: 'Inspect paired readings' })]);
      if (!full) add(group, layout);
      add(layout, table(pairs));
      if (pairs.changes) add(layout, h('details', { 'class': 'passage-text compare-pairs' }, [
        h('summary', { text: 'Compare B with A' }), table(pairs.changes)]));
    }
    var label = passages.length === 1 ? (x.jsonValue ? 'Inspect selected JSON value' : 'Inspect exact text') : 'Inspect ' + passages.length + ' excerpts';
    add(group, h('details', { 'class': 'passage-text' }, [h('summary', { text: label })]
      .concat(passages.map(function (m) { return passageFig(m, full, true); }))));
    return group;
  }
  function passageFig(x, full, grouped) {
    var citationStatus = x.states ? ' (' + x.states + ')' : '';
    var cap = h('figcaption', null, grouped ? [x.where || x.selector, x.verified || x.checkedValue ? citationStatus : ''] :
      [x.jsonValue ? 'Selected JSON value from ' : 'Excerpt from ', x.src ? link(x.src, x.srcTitle) : x.srcTitle, x.where ? ', ' + x.where : '', citationStatus]);
    var fig = h('figure', { 'class': 'excerpt' }, [cap, x.text !== null && x.text !== undefined ? h('pre', { text: x.text }) : h('p', { text: 'The bytes could not be read back.' }),
      x.header ? h('p', { 'class': 'secondary' }, ['Column names in that file: ', h('code', { text: x.header })]) : null]);
    // Preserve aligned columns on narrow screens. Prose wraps by default.
    if (x.text && x.text.includes('\n') && /\S(?: {2,}|\t)\S/.test(x.text)) {
      add(cap, h('label', { 'class': 'wrap-lines' }, [h('input', {type:'checkbox'}), ' Wrap lines']));
    }
    if (full) {
      fig.appendChild(h('details', { 'class': 'more' }, [h('summary', { text: 'Selector and file' }), h('ul', null, [
        x.cite ? h('li', null, ['Cited as: ' + x.cite]) : null,
        h('li', null, [x.selector + ' · ' + x.selectorStatus]),
        h('li', null, [x.quoteStatus]),
        h('li', null, ['File: ', x.art ? link(x.art) : 'unknown'])]), copyLine('Read the bytes yourself:', x.cmd)]));
    }
    return fig;
  }

  // ---- blocks of a record screen ----------------------------------------
  function block(b) {
    var out = h('section', { 'class': 'block block-' + b.t });
    if (b.h) out.appendChild(h('h3', null, [b.h, b.t === 'derived' || b.derived ? ' ' : null, b.t === 'derived' ? derivedTag(b.note) : (b.derived ? derivedTag(b.derived) : null)]));
    switch (b.t) {
      case 'text': out.appendChild(h('p', { text: b.v })); break;
      case 'derived': if (!b.h) out.appendChild(derivedTag(b.note)); out.appendChild(h('p', { text: b.v })); break;
      case 'list': out.appendChild(h('ul', null, b.v.map(function (v) { return h('li', { text: v }); }))); break;
      case 'quote': out.appendChild(h('blockquote', { text: b.v })); break;
      case 'refs':
        if (b.lead) out.appendChild(h('p', { text: b.lead }));
        var refRow = function (r) {
          var li = row(r.id, null, null);
          if (b.badges) { var old = li.querySelector('.badges'); if (old) old.parentNode.replaceChild(h('span', { 'class': 'badges' }, b.badges.map(function (k) { return badge(k, false); })), old); }
          if (r.role) li.insertBefore(h('p', { 'class': 'role' + (b.roleText ? ' text' : ''), text: r.role }), li.firstChild);
          if (r.ex) add(li, excerptFig(r.id, false));
          return li;
        };
        var cut = b.v.length > 6 && b.h !== 'What is against it' ? 5 : b.v.length;
        out.appendChild(h('ul', { 'class': 'rows' }, b.v.slice(0, cut).map(refRow)));
        if (cut < b.v.length) out.appendChild(h('details', { 'class': 'more show-all' }, [h('summary', { text: 'Show all ' + b.v.length + ' (' + (b.v.length - cut) + ' more)' }),
          h('ul', { 'class': 'rows' }, b.v.slice(cut).map(refRow))]));
        break;
      case 'excerpt': add(out, excerptFig(b.id, true)); break;
      case 'badges': out.appendChild(h('ul', { 'class': 'inline' }, b.v.map(function (p) { return h('li', null, [p[0] + ': ', badge(p[1], true)]); }))); break;
      case 'rich': out.appendChild(h('p', null, b.v.map(function (p) { return typeof p === 'string' ? p : link(p.id); }))); break;
      case 'synopsis':
        out.className += ' synopsis ' + b.state;
        out.firstChild.appendChild(document.createTextNode(' '));
        out.firstChild.appendChild(badge(b.state, true));
        add(out, [h('blockquote', { text: b.v }), b.why ? h('p', { text: b.why }) : null, diff(b.diff), b.ann ? h('p', null, link(b.ann, 'Open this synopsis')) : null]);
        break;
      case 'diff': add(out, diff(b.v, true)); break;
      case 'table': out.appendChild(table(b)); break;
      case 'matrix': out.appendChild(matrix(b)); break;
      case 'lesson':
        add(out, [h('p', { 'class': 'big', text: b.v }), h('p', null, [badge(b.label, true), ' ', badge(b.review, true), ' ',
          derivedTag('The product labels lessons only as unreviewed proposals; this viewer derives the first label from the status of each record the lesson cites.')]),
        h('p', null, [h('strong', { text: 'Applies when: ' }), b.applies || '']),
        h('p', null, [h('strong', { text: 'Limits stated by its author: ' }), b.limits || '']),
        h('p', { text: 'It rests on:' }),
        h('ul', { 'class': 'rows' }, b.rests.map(function (x) {
          var r = R[x.id];
          return h('li', null, [h('a', { href: '#' + x.id, 'class': 'row' }, [badge(x.badge, false), h('span', { 'class': 'row-title', text: r ? r.short : x.id })]),
            h('p', { 'class': 'row-note', text: x.what })]);
        }))]);
        break;
    }
    return out;
  }
  function diff(rows, open) {
    if (!rows || !rows.length) return null;
    var dl = h('dl', { 'class': 'diff' });
    rows.forEach(function (r) {
      add(dl, [h('dt', { text: r[0] }), h('dd', null, [h('span', { 'class': 'was', text: 'Was: ' }), r[1]]), h('dd', null, [h('span', { 'class': 'now', text: 'Now: ' }), r[2]])]);
    });
    if (open) return dl;
    return h('details', { 'class': 'more' }, [h('summary', { text: 'What changed (' + rows.map(function (r) { return r[0]; }).join(', ') + ')' }), dl]);
  }
  // Options (rows, chosen first) against criteria (columns, hard first). Each cell is glyph + word and links to
  // its comparison. Uncertain cells carry a "?" with the reason; they are lightly shaded, and on the uncertain view the result is also dotted-underlined (a shape, not only a colour).
  var OUTCOME = { meets: 'Meets', partially_meets: 'Partly', fails: 'Fails', unknown: 'Unknown' };
  function gridLink(x) {
    var a = link(x.id, x.name);
    if (x.full && x.full !== x.name) { a.setAttribute('title', x.full); a.setAttribute('aria-label', x.full); }
    return a;
  }
  function matrix(b) {
    var head = h('tr', null, [h('th', { scope: 'col', 'class': 'corner', text: 'Option' })].concat(b.cols.map(function (c) {
      return h('th', { scope: 'col' }, [gridLink(c), c.hard ? h('span', { 'class': 'mark' }, [badge('hard', false)]) : null]);
    })));
    var rows = b.rows.map(function (r, i) {
      return h('tr', { 'class': r.chosen ? 'chosen' : null }, [h('th', { scope: 'row' }, [gridLink(r), r.chosen ? h('span', { 'class': 'mark' }, [badge('chosen', false)]) : null])]
        .concat(b.cells[i].map(function (cell, j) {
          var label = b.cols[j].name + (b.cols[j].hard ? ' (hard)' : '');
          var aria = (b.cols[j].full || b.cols[j].name) + (b.cols[j].hard ? ' (hard)' : '');
          if (!cell) return h('td', { 'class': 'none', 'data-label': label }, [h('span', { 'class': 'muted', text: 'No comparison' })]);
          var s = st(cell.outcome);
          return h('td', { 'class': cell.unc ? 'unc' : null, 'data-label': label, title: aria }, [
            h('a', { href: '#' + cell.id, 'class': 'cell tone-' + s[2] }, [h('span', { 'class': 'glyph', 'aria-hidden': 'true', text: s[1] }), ' ' + (OUTCOME[cell.outcome] || s[0])]),
            cell.unc ? h('span', { 'class': 'q', tabindex: '0', 'data-tip': cell.why, 'data-tip-title': 'Uncertain' }, ['?', h('span', { 'class': 'sr', text: ' Uncertain: ' + cell.why })]) : null]);
        })));
    });
    var cap = h('caption', null, ['Rows are options, the chosen one first; columns are criteria, hard ones first.' + (b.unc ? ' A "?" marks an uncertain comparison.' : '') + (b.labelNote ? ' Header labels are shortened ' : ''),
      b.labelNote ? derivedTag(b.labelNote) : null]);
    var t = h('table', { 'class': 'matrix' + (b.highlight ? ' hl' : '') }, [cap,
      h('thead', null, head), h('tbody', null, rows)]);
    return h('div', { 'class': 'matrix-wrap' }, t);
  }
  function table(b) {
    var head = h('tr', null, [h('th', { scope: 'col', text: b.rk })].concat(b.cols.map(function (c) { return h('th', { scope: 'col', text: c }); })));
    var body = b.rows.map(function (r) {
      return h('tr', null, [h('th', { scope: 'row' }, [b.linkRows ? link(r[0], r[0]) : r[0]])].concat(r[1].map(function (cell) {
        var values = cell.magnitude === undefined ? [cell.v] :
          [h('meter', { 'aria-hidden': 'true', min: '0', max: b.maximum, value: cell.magnitude }), cell.v];
        return h('td', null, values.concat((cell.refs || []).map(function (id) { return [' ', link(id, '→ ' + (R[id] ? R[id].kind.toLowerCase() : 'record'))]; }).reduce(function (a, b) { return a.concat(b); }, [])));
      })));
    });
    var cap = b.caption ? [b.caption, ' ', derivedTag(b.derived)] : ['Rows: ' + b.rk + '. Columns: ' + b.ck + '.'];
    return h('div', { 'class': 'scroll' }, h('table', { 'class': b.caption ? 'readings' : null },
      [h('caption', null, cap), h('thead', null, head), h('tbody', null, body)]));
  }

  // ---- views ------------------------------------------------------------
  function crumbs(section, here) {
    var nav = h('nav', { 'class': 'crumbs', 'aria-label': 'Where you are' });
    add(nav, h('button', { type: 'button', 'class': 'back', text: '← Back' }));
    var trail = h('ol');
    add(trail, h('li', null, h('a', { href: '#overview', text: 'Overview' })));
    if (section && S[section] && section !== here) add(trail, h('li', null, link(section, S[section].name)));
    add(trail, h('li', { 'aria-current': 'page', text: here && S[here] ? S[here].name : (here && R[here] ? R[here].kind : here) }));
    add(nav, trail);
    return nav;
  }

  function recordView(id) {
    var r = R[id];
    var v = h('article', { 'class': 'view record' });
    add(v, [crumbs(r.section, id), h('p', { 'class': 'kicker' }, [r.kind, r.handle ? ' \u00b7 ' : null, r.handle ? h('span', { 'class': 'handle', title: HANDLE_NOTE, text: r.handle }) : null]),
      h('h2', { tabindex: '-1', text: r.title })]);
    if (r.badges.length) {
      add(v, h('ul', { 'class': 'status' }, r.badges.map(function (k) {
        return h('li', null, [badge(k, true), ' ', h('span', { 'class': 'meaning', text: st(k)[3] })]);
      })));
    }
    if (r.subtitle) add(v, h('p', { 'class': 'subtitle', text: r.subtitle }));
    // Group each block with the unlabelled blocks that continue it.
    var units = [];
    r.blocks.forEach(function (b) { if (b.h || !units.length) units.push([b]); else units[units.length - 1].push(b); });
    var lead = r.lead || [];
    var first = [], rest = [], minor = [];
    lead.forEach(function (name) { units.forEach(function (u) { if (u[0].h === name && first.indexOf(u) < 0) first.push(u); }); });
    units.forEach(function (u) {
      if (first.indexOf(u) >= 0) return;
      var b = u[0];
      var short = u.length === 1 && ((b.t === 'text' && String(b.v).length <= 60) || (b.t === 'list' && b.v.length === 1 && String(b.v[0]).length <= 60));
      (short ? minor : rest).push(u);
    });
    if (first.length) add(v, h('div', { 'class': 'lead' }, first.map(function (u) { return u.map(block); }).reduce(function (a, x) { return a.concat(x); }, [])));
    rest.forEach(function (u) { u.forEach(function (b) { add(v, block(b)); }); });
    if (minor.length === 1) { minor[0].forEach(function (b) { add(v, block(b)); }); minor = []; }
    if (minor.length) {
      var dl = h('dl', { 'class': 'details' });
      minor.forEach(function (u) { var b = u[0]; add(dl, [h('dt', { text: b.h }), h('dd', { text: b.t === 'list' ? b.v[0] : b.v })]); });
      add(v, h('details', { 'class': 'more details-box' }, [h('summary', { text: 'Details (' + minor.length + ')' }), dl]));
    }
    var ids = h('details', { 'class': 'more ids' }, [h('summary', { text: 'ID and commands' })]);
    if (r.rid) add(ids, copyLine('ID' + (r.rev ? ' (revision ' + r.rev + ')' : '') + ':', r.rid));
    if (r.step) add(ids, h('p', { 'class': 'secondary', text: 'Accepted at step ' + r.step + ' of the case journal' + (r.recorded ? ', recorded ' + r.recorded : '') + '.' }));
    r.cmds.forEach(function (c) { add(ids, copyLine(c[0] + ':', c[1])); });
    add(v, ids);
    return v;
  }

  function sectionView(name) {
    var s = S[name];
    var v = h('section', { 'class': 'view list' });
    // One plain sentence on what the section is for; a derived grouping is marked inline.
    add(v, [crumbs(null, name), h('h2', { tabindex: '-1' }, [name === 'conclusions' ? 'Findings' : s.name, s.count !== undefined ? h('span', { 'class': 'count', text: ' (' + s.count + ')' }) : null]),
      s.intro ? h('p', { 'class': 'intro' }, [s.intro, s.derived ? ' ' : null, s.derived ? derivedTag(s.derived) : null]) : null]);
    if (name === 'conclusions' || name === 'evidence') {
      var related = name === 'conclusions' ? ['explanations', 'reviews', 'gaps'] : ['sources', 'tests'];
      add(v, h('p', { 'class': 'browse' }, related.filter(function (key) {
        return S[key].groups.some(function (g) { return g.rows.length; });
      }).map(function (key) { return link(key, S[key].name); })));
    }
    if (s.matrix) add(v, h('div', { 'class': 'group' }, [s.matrix.h ? h('h3', { text: s.matrix.h }) : null, matrix(s.matrix)]));
    s.groups.forEach(function (g) {
      if (!g.rows.length && !g.empty) return;
      var list = h('ul', { 'class': 'rows' }, g.rows.map(function (id) {
        var item = row(id, null, g.tag ? g.tag[id] : null, g.badge, g.over ? g.over[id] : null);
        if (name === 'conclusions' && R[id]) item.querySelector('.row-title').textContent = R[id].title;
        return item;
      }));
      var inner = [g.def ? h('p', { 'class': 'definition', text: g.def }) : null, g.rows.length ? list : h('p', { text: g.empty }), g.cmd ? copyLine(null, g.cmd) : null];
      var head = [g.badge ? badge(g.badge, true) : null, g.badge ? ' ' : null, g.badge ? null : (g.link ? link(g.link, g.h) : g.h), h('span', { 'class': 'count', text: ' (' + g.rows.length + ')' }), g.derived ? ' ' : null, g.derived ? derivedTag(g.derived) : null];
      if (g.old) add(v, h('details', { 'class': 'old' }, [h('summary', null, [g.h, h('span', { 'class': 'count', text: ' (' + g.rows.length + ')' })]), h('p', { 'class': 'definition', text: 'Kept as history; shown collapsed.' })].concat(inner)));
      else add(v, h('div', { 'class': 'group' }, [h('h3', null, head)].concat(inner)));
    });
    if (s.stop) {
      add(v, h('div', { 'class': 'group' }, [h('h3', { text: 'Or stop here' }), h('p', { text: s.stop.reason }),
        h('ul', null, s.stop.alts.map(function (a) { return h('li', null, [a[0], h('details', { 'class': 'more' }, [h('summary', { text: 'Command' }), copyLine(null, a[1])])]); }))]));
    }
    if (s.audit && s.audit.length) {
      add(v, h('div', { 'class': 'group' }, [h('h3', { text: 'Structural audit at this snapshot' }), h('ul', null, s.audit.map(function (a) {
        return h('li', null, [a.v + ' (' + a.sev + '; on '].concat(a.refs.map(function (id, i) {
          var l = a.labels && a.labels[i];
          return [i ? ', ' : '', l ? parts([{ a: id, t: l, title: R[id] ? R[id].title : null }])[0] : link(id)];
        }).reduce(function (x, y) { return x.concat(y); }, [])).concat([')']));
      }))]));
    }
    if (s.limits && s.limits.length) add(v, h('details', { 'class': 'more' }, [h('summary', { text: 'What these gaps do not mean' }), h('ul', null, s.limits.map(function (l) { return h('li', { text: l }); }))]));
    return v;
  }

  // The summary. In variant B every line is a link to one detail screen.
  function line(label, target, content) {
    var li = h('li', { 'class': 'line', 'data-line': label.replace(/[^A-Za-z]+/g, '-').toLowerCase() });
    add(li, h('p', { 'class': 'label', text: label }));
    add(li, target ? h('a', { href: '#' + target, 'class': 'line-link' }, content) : h('div', null, content));
    return li;
  }
  // Three groups: the answer, how far to trust it, what is still open. Labels sit above their content.
  function group(title, lines) {
    var slug = 'g-' + title.replace(/[^A-Za-z]+/g, '-').toLowerCase().replace(/-+$/, '');
    return h('section', { 'class': 'sgroup', 'aria-labelledby': slug }, [h('h3', { id: slug, 'class': 'sgroup-h', text: title }),
      h('ul', { 'class': 'lines' }, lines)]);
  }
  function links(ids) {
    var out = [];
    ids.forEach(function (id, i) { if (i) out.push(', '); out.push(link(id)); });
    return out;
  }
  function total(list) { return list.reduce(function (a, t) { return a + t[1]; }, 0); }
  // A derived mark: a small superscript with its note as a tooltip. Numbered marks match a footnote.
  function dmark(n, note) {
    return h('sup', { 'class': 'dmark', tabindex: '0', 'data-tip': note, 'data-tip-title': 'Derived by this viewer' },
      [n ? String(n) : '*', h('span', { 'class': 'sr', text: ' (derived: ' + note + ')' })]);
  }
  // Row text from the model: plain strings, and links that cover only a noun or a count.
  function parts(list) {
    return (list || []).map(function (p) {
      if (typeof p === 'string') return p;
      var a = link(p.a, p.t);
      if (p.title) a.setAttribute('title', p.title);
      if (p.t.length <= 20) a.classList.add('nw');
      return a;
    });
  }
  // A tally: a thin bar in the status colours, and the same counts as text, each with a matching swatch.
  function tallyBar(bar) {
    return h('span', { 'class': 'bar', 'aria-hidden': 'true' }, bar.map(function (x) {
      var seg = h('span', { 'class': 'seg tone-' + st(x.k)[2] });
      seg.style.flexGrow = String(x.n);
      return seg;
    }));
  }
  function tallyText(bar) {
    var out = [];
    bar.forEach(function (x, i) {
      if (i) out.push(' \u00b7 ');
      out.push(h('span', { 'class': 'count-item' }, [h('span', { 'class': 'swatch tone-' + st(x.k)[2], 'aria-hidden': 'true' }), x.n + ' ' + x.w]));
    });
    return out;
  }
  function trustRow(r) {
    // The bar has its own column on the right, aligned across rows; a row without one lets its text use that column.
    var compare = r.bar && r.bar.length > 1;
    var text = h('span', { 'class': 'ttext' + (compare ? '' : ' wide') }, parts(r.parts).concat(r.bar ? tallyText(r.bar) : []).concat(parts(r.after))
      .concat(r.mark ? [dmark(r.mark, D.summary.trust.notes[r.mark - 1])] : []));
    return h('li', { 'class': 'trow', 'data-line': r.label.replace(/[^A-Za-z]+/g, '-').toLowerCase() },
      [h('span', { 'class': 'tlabel', text: r.label }), text, compare ? tallyBar(r.bar) : null]);
  }
  // Only direct references supplied with this answer. Leave other evidence,
  // even on the same question, in its own record.
  function basisPanel(answer, guide) {
    var ids = answer.basis;
    if (!ids.length) return null;
    var panel = h('details', { 'class': 'basis', 'data-key': (guide ? 'guide-basis-' : 'basis-') + answer.id }, [
      h('summary', { text: (guide ? 'Evidence cited by this conclusion (' : 'Evidence for this answer (') + ids.length + ')' })]);
    var list = h('ol');
    ids.forEach(function (id) {
      var r = R[id];
      var item = h('li');
      if (r) {
        add(item, [h('p', { 'class': 'evidence-label' }, [link(id, r.kind + ' →'), ' ', badges(id, true)]),
          h('p', { text: r.title }), excerptFig(id, false)]);
      } else add(item, 'Record unavailable');
      add(list, item);
    });
    add(panel, list);
    return panel;
  }

  // Emphasize a short opening sentence in place. Keep the complete
  // statement, including punctuation, together in the reading order.
  function opening(text, maxLength = 105) {
    if (!window.Intl?.Segmenter) return null;
    var first = new Intl.Segmenter('en', { granularity: 'sentence' }).segment(text)[Symbol.iterator]().next().value;
    if (!first) return null;
    var lead = first.segment.trimEnd();
    if (lead.length > maxLength || lead.length < 6 || !/[.!?]$/.test(lead) || /(?:\.\.|\b(?:e\.g|i\.e|etc|vs|Fig|Dr))\.$/i.test(lead)) return null;
    return [h('span', { 'class': 'opening', text: lead }), text.slice(lead.length)];
  }

  function soloConclusion(s) {
    return s.cards.length === 1 && s.cards[0].kind === 'conclusion' && !currentGuide();
  }

  // Values and row order come directly from a verified passage. All columns
  // in this source share a zero and scale. Sign alone doesn't imply benefit.
  function changeTable(group) {
    var peak = 0;
    group.rows.forEach(function (r) {
      r.values.forEach(function (v) { peak = Math.max(peak, Math.abs(v.value)); });
    });
    var headings = [h('th', { scope: 'col', text: 'Source row' })].concat(group.columns.map(function (name) {
      return h('th', { scope: 'col', text: name });
    }));
    var rows = group.rows.map(function (r) {
      var name = link(r.route, r.name);
      add(name, h('span', { 'class': 'line-number', text: ' · ' + r.line }));
      name.setAttribute('aria-label', r.name + ', open evidence for line ' + r.line);
      return h('tr', null, [h('th', { scope: 'row' }, name)].concat(r.values.map(function (v) {
        var bar = h('i', { 'class': v.value < 0 ? 'negative' : 'positive' });
        bar.style.width = (peak ? Math.abs(v.value) / peak * 50 : 0) + '%';
        return h('td', null, [h('div', { 'class': 'delta' }, [
          h('span', { 'class': 'track', 'aria-hidden': 'true' }, bar),
          h('span', { text: v.text })])]);
      })));
    });
    return h('figure', { 'class': 'changes' }, [
      h('figcaption', null, [link(group.source.route, group.source.name), ' · cited rows only']),
      h('div', { 'class': 'scroll' }, h('table', null, [
        h('caption', { 'class': 'sr', text: 'Recorded percentage changes in ' + group.source.name }),
        h('thead', null, h('tr', null, headings)), h('tbody', null, rows)]))]);
  }

  function storyFields(card) {
    var fields = {};
    R[card.id].blocks.forEach(function (b) { if (b.overview) fields[b.overview] = b; });
    return fields;
  }

  function answerContext(card, guide) {
    var record = R[card.id], fields = storyFields(card);
    var key = (guide ? 'guide-' : '') + card.id;
    var out = h('div', { 'class': 'answer-context' });
    function section(title, body, kind) {
      add(out, h('div', { 'class': 'context-part ' + kind }, [h('h4', { text: title })].concat(body)));
    }
    function words(b) {
      var lines = Array.isArray(b.v) ? b.v : [b.v];
      return lines.length === 1 ? h('p', { text: lines[0] }) :
        h('ul', null, lines.map(function (v) { return h('li', { text: v }); }));
    }
    if (fields.significance) section(fields.significance.h, words(fields.significance), 'meaning');
    if (fields.outcome) section(fields.outcome.h, words(fields.outcome), 'outcome');
    if (fields.tradeoffs) section(fields.tradeoffs.h, words(fields.tradeoffs), 'tradeoffs');
    if (fields.change) section(card.kind === 'decision' ? 'When to reopen' : 'What would change the answer', words(fields.change), 'reconsider');
    if (fields.experiment) section('What was tested', [words(fields.experiment), fields.test ? table(fields.test) : null], 'experiment');
    var comparisons = (record.comparisons || []).slice().sort(function (a, b) { return b.rows.length - a.rows.length; });
    if (comparisons.length) {
      var figures = comparisons.map(changeTable);
      var first = figures.shift();
      section('Measured changes', [first, figures.length ? h('details', { 'data-key': 'sources-' + key }, [
        h('summary', { text: 'Other cited comparisons (' + figures.length + ')' })].concat(figures)) : null], 'measured');
    }
    if (fields.scope && !record.objectionScope) add(out, h('p', { 'class': 'case-scope' }, [h('strong', { text: 'Scope · ' }), fields.scope.v]));
    if (card.earlier.length) {
      var trail = h('details', { 'class': 'history-trail', 'data-key': 'earlier-' + key }, [
        h('summary', { text: 'How the answer changed (' + card.earlier.length + ')' })]);
      card.earlier.forEach(function (step) {
        var old = R[step.id];
        add(trail, h('div', { 'class': 'earlier' }, [
          h('p', null, [link(step.id, 'Earlier ' + card.kind), ' ', badges(step.id, true)]),
          h('p', { text: old.title }),
          step.reason ? h('p', null, [h('strong', { text: 'Why it changed · ' }), step.reason]) : null,
          step.evidence.length ? h('p', null, ['Evidence cited for the change · '].concat(links(step.evidence))) : null,
          link(step.next, step.next === card.id ? 'Current ' + card.kind + ' →' : 'Replacement →')]));
      });
      add(out, trail);
    }
    if (!out.childElementCount) return null;
    return out;
  }

  // The short title is cut at a character count. Allow a little more
  // space here for a complete thought, and mark every omitted ending.
  function findingPreview(text) {
    var prefix = Array.from(text).slice(0, 165).join('');
    if (prefix === text) return text;
    var first = opening(text, 165)?.[0].textContent;
    if (first && first.length >= 45) return first + ' …';
    var boundary = prefix.replace(/\s+\S*$/, '');
    return (boundary.length >= 80 ? boundary : prefix) + '…';
  }

  function answerCard(card) {
    var id = card.id;
    var li = h('li', { 'class': 'line answer', 'data-line': 'current-' + card.kind, 'data-answer': id });
    var heading = currentGuide()?.content.querySelector('[data-finding="' + id + '"]');
    if (heading) add(li, h('h4', { 'class': 'answer-heading', text: heading.textContent }));
    add(li, h('p', { 'class': 'label' }, [
      h('a', { 'class': 'inspect', href: '#' + id, text: card.kind + ' →', 'aria-label': 'Read ' + card.kind + ' ' + id }),
      badges(id, true),
      card.confidence ? h('span', { 'class': 'secondary', text: 'Confidence · ' + card.confidence }) : null]));
    var single = soloConclusion(D.summary);
    var text = R[id].title;
    var claim = h('p', { 'class': 'big' }, (single && opening(text)) || text);
    add(li, claim);
    // A normal paragraph reads before its limit. A long analysis must
    // still leave its qualification near the top of the screen.
    var limit = qualification(card);
    if (limit) li.insertBefore(limit, text.length > (single ? 550 : 350) ? claim : null);
    var basis = basisPanel(card);
    add(li, [answerContext(card, false), basis]);
    if (D.summary.cards.length > 1) {
      // One disclosure per finding, with the full text, limits and direct
      // evidence together. Never paraphrase or discard a caution in the index.
      var record = R[id], flags = [];
      if (record.objections?.length) flags.push('Objection');
      if (card.but?.contradiction.length) flags.push('Conflicting evidence');
      if (card.but?.conditions.length) flags.push('Unresolved conditions');
      if (limit && !flags.length) flags.push('Limits');
      var meta = [st(record.badges[0])[0]];
      if (record.badges[1] && record.badges[1] !== 'current') meta.push(st(record.badges[1])[0]);
      if (card.basis.length) meta.push(card.basis.length + (card.basis.length === 1 ? ' citation' : ' citations'));
      var preview = h('summary', null, [
        h('span', { 'class': 'finding-meta' }, [meta.join(' · '),
          flags.length ? h('span', { 'class': 'caution', text: ' · ' + flags.join(' · ') }) : null]),
        h('span', { 'class': 'preview', text: heading?.textContent || findingPreview(text) })]);
      var fold = h('details', { 'class': 'finding', 'data-key': 'finding-' + id }, preview);
      if (basis) preview.addEventListener('click', function () { if (!fold.open) basis.open = true; });
      while (li.firstChild) fold.appendChild(li.firstChild);
      if (card.questions.length === 1) {
        var q = card.questions[0];
        add(fold, h('p', { 'class': 'source-question' }, ['Question · ', link(q, R[q].title), ' ', badges(q, true)]));
      }
      add(li, fold);
    }
    return li;
  }

  function qualification(card, guide) {
    var b = card.but;
    var record = R[card.id];
    var limit = h('div', { 'class': 'but' });
    if (record.objectionScope) add(limit, h('p', null, [h('strong', { text: 'Scope · ' }), record.objectionScope]));
    if (b) {
      var named = b.conditions.filter(function (x) { return x.id && x.label; });
      if (named.length) {
        var names = [];
        named.forEach(function (x, i) {
          if (i) names.push(', ');
          names.push(parts([{ a: x.id, t: x.label, title: x.title !== x.label ? x.title : null }])[0]);
        });
        add(limit, h('p', null, [h('strong', { text: named.length === 1 ? 'Unresolved condition · ' : 'Unresolved conditions · ' })]
          .concat(names).concat(b.note ? [dmark(null, b.note)] : [])));
      } else if (b.text) {
        add(limit, h('p', null, [h('strong', { text: 'Limit · ' }), b.text]));
      }
      if (b.contradiction.length) add(limit, h('p', { 'class': 'see' }, ['Conflicting evidence · '].concat(links(b.contradiction))));
    }
    var caveats = (storyFields(card).caveats?.v || []).filter(function (text) { return text !== b?.text; });
    if (caveats.length) {
      var extra = h('details', { 'class': 'other-limits', 'data-key': (guide ? 'guide-limits-' : 'limits-') + card.id }, [
        h('summary', { text: (b?.text ? 'Other limits' : 'Limits') + ' (' + caveats.length + ')' }),
        h('ul', null, caveats.map(function (text) { return h('li', { text: text }); }))]);
      add(limit, extra);
    }
    (record.objections || []).forEach(function (id) {
      add(limit, h('p', { 'class': 'see' }, ['Objection · ', badges(id, true), ' ', link(id)]));
    });
    return limit.childNodes.length ? limit : null;
  }

  // The guide may describe just one result in a long case. Use the exact
  // source at this head, never the first or most recently reviewed card.
  function guideIntro(template, overview) {
    var note = template.content.querySelector('aside').cloneNode(true);
    var credit = note.querySelector('.guide-credit');
    var source = credit.querySelector('a');
    var card = D.summary.cards.find(function (c) { return '#' + c.id === source.hash; });
    if (!overview || !card || card.kind !== 'conclusion') return note;
    var record = R[card.id];
    source.textContent = 'Source conclusion →';
    credit.replaceChildren(source, badges(card.id, true));
    var context = [];
    if (record.badges.includes('candidate')) context.push('Not yet validated');
    if (!card.questions.length && D.summary.cards.length > 1) context.push('No linked question');
    if (context.length) add(credit, h('span', { text: context.join(' · ') }));
    var background = note.querySelector('.guide-background');
    var section = h('div', { 'class': 'guide-focus' }, [
      note, qualification(card, true), answerContext(card, true), basisPanel(card, true), background]);
    return section;
  }

  function repeatsTitle(text) {
    return text === M.title || (M.title.endsWith('…') && text.startsWith(M.title.slice(0, -1).trimEnd()));
  }

  function findingSection(card) {
    var record = R[card.id], state = record.badges[0];
    if (record.objections?.length || card.but?.contradiction.length || card.but?.conditions.length) return 'Needs attention';
    if (card.kind === 'decision') {
      if (state === 'accepted') return 'Decisions made';
      if (state === 'proposed') return 'Still being tested';
    } else if (record.badges[1] === 'current') {
      if (state === 'validated') return 'What we know';
      if (state === 'candidate' || state === 'review_ready') return 'Still being tested';
    }
    return 'Needs attention';
  }

  // Use the whole set of linked questions as the group key. A result covering
  // two questions appears once and names both. Journal order conveys no vote.
  function findingGroups(s) {
    var groups = new Map(), unlinked = [], linked = new Set();
    s.cards.forEach(function (card) {
      if (!card.questions.length) { unlinked.push(card); return; }
      var key = card.questions.join(',');
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(card);
      card.questions.forEach(function (id) { linked.add(id); });
    });
    var lines = [];
    if (!(s.cards.length > 1 && s.openQuestionIds.includes(s.questionId)) &&
        !linked.has(s.questionId) && s.question && !s.questionAnswers.some(function (q) { return q.id === s.questionId; })) {
      if (s.questionId !== s.case) {
        lines.push(line('Question', s.questionId, [repeatsTitle(s.question) ? 'Case question' : s.question, ' ', badges(s.questionId, false)]));
      } else if (!repeatsTitle(s.question)) lines.push(line('Objective', s.case, [s.question]));
    }
    function questionGroup(cards) {
      var ids = cards[0].questions;
      var headings = s.cards.length > 1 && cards.length === 1 && ids.length === 1 ? [] : ids.map(function (id) {
        if (ids.length === 1 && (repeatsTitle(R[id].title) || cards.every(function (card) {
          return currentGuide()?.content.querySelector('[data-finding="' + card.id + '"]');
        }))) {
          return h('span', { 'class': 'question-ref' }, [link(id, 'View question'), ' ', badges(id, true)]);
        }
        return h('h4', { 'class': 'finding-question' }, [link(id, R[id].title), ' ', badges(id, true),
          dmark(null, 'Grouped by the question on a decision or a confirmed explanation, or by a question resolution that cites the conclusion.')]);
      });
      // Surface the recorded decision state before its supporting analysis.
      cards.sort(function (a, b) { return Number(b.kind === 'decision') - Number(a.kind === 'decision'); });
      return h('li', { 'class': 'line' }, headings.concat(h('ul', { 'class': 'lines' }, cards.map(answerCard))));
    }
    var many = s.cards.length > 1;
    if (!many) groups.forEach(function (cards) { lines.push(questionGroup(cards)); });
    if (!many && unlinked.length) {
      lines.push(h('li', { 'class': 'line' }, [
        groups.size ? h('h4', { 'class': 'finding-question', text: 'Other findings without a linked question' }) : null,
        h('ul', { 'class': 'lines' }, unlinked.map(answerCard))]));
    }
    if (!s.cards.length) {
      s.questionAnswers.forEach(function (q) {
        lines.push(h('li', { 'class': 'line answer', 'data-answer': q.id }, [
          h('h4', { 'class': 'finding-question' }, [link(q.id, repeatsTitle(R[q.id].title) || (currentGuide() && s.questionAnswers.length === 1) ? 'View question' : R[q.id].title), ' ', badges(q.id, true)]),
          h('p', { 'class': 'big', text: q.answer }), basisPanel(q)]));
      });
      if (!s.questionAnswers.length) {
        lines.push(line('Investigation status', 'conclusions', [s.rejected ? 'No current finding. See earlier findings →' : 'No current conclusion or decision.']));
      }
      if (s.observations.length) {
        var recent = s.observations.slice(-3).reverse();
        lines.push(h('li', { 'class': 'line' }, [
          h('p', { 'class': 'label' }, [link('evidence', s.observations.length === 1 ? '1 observation' : s.observations.length + ' observations'),
            s.observations.length > recent.length ? ' · latest ' + recent.length : '']),
          h('ul', { 'class': 'rows compact' }, recent.map(function (id) { return row(id); }))]));
      } else if (!s.questionAnswers.length) {
        lines.push(line('Evidence', 'evidence', ['No observations recorded yet.']));
      }
    }
    var remaining = s.openQuestionIds.filter(function (id) { return !linked.has(id) && id !== s.questionId; });
    function outstanding(ids, section, title) {
      if (!ids.length) return;
      var list = h('ul', { 'class': 'rows compact' }, ids.map(function (id) { return row(id); }));
      if (ids.length > 3) list = h('details', { 'class': 'more' }, [
        h('summary', { text: R[ids[0]].short + ' · ' + (ids.length - 1) + ' more' }), list]);
      lines.push(h('li', { 'class': 'line' }, [
        h('p', { 'class': 'label' }, [link(section, title + ' (' + ids.length + ')')]), list]));
    }
    // Keep unresolved questions within reach even when a dozen long
    // conclusions precede them. A link does not imply resolution.
    if (s.cards.length > 1 && s.openQuestionIds.length) {
      var questions = s.openQuestionIds;
      lines.push(h('li', { 'class': 'line' }, [
        h('details', { 'class': 'pending-questions', 'data-key': 'open-questions' }, [
          h('summary', { text: questions.length === 1 ? '1 open question' : questions.length + ' open questions' }),
          h('ul', null, questions.map(function (id) {
            return h('li', null, [link(id, R[id].title),
              linked.has(id) ? h('span', { 'class': 'secondary', text: ' · Linked finding, still open' }) : null]);
          }))])]));
    } else if (!many) outstanding(remaining, 'conclusions', 'Open questions without a linked finding');
    outstanding(s.openComparisons, 'comparisons', 'Unresolved comparisons');
    if (many) {
      var overview = h('div', { 'class': 'digest' });
      var index = h('nav', { 'class': 'finding-index', 'aria-label': 'Jump to findings' });
      add(overview, index);
      if (lines.length) add(overview, h('ul', { 'class': 'lines outstanding' }, lines));
      ['Needs attention', 'Decisions made', 'What we know', 'Still being tested'].forEach(function (title) {
        var belongs = function (c) { return findingSection(c) === title; };
        var count = s.cards.filter(belongs).length;
        if (!count) return;
        var rows = [];
        groups.forEach(function (cards) {
          var matches = cards.filter(belongs);
          if (matches.length) rows.push(questionGroup(matches));
        });
        var other = unlinked.filter(belongs);
        if (other.length) rows.push(h('li', { 'class': 'line' }, [
          h('h4', { 'class': 'no-question', text: 'No linked question' }),
          h('ul', { 'class': 'lines' }, other.map(answerCard))]));
        var lane = group(title, rows);
        var header = lane.querySelector('h3');
        add(header, h('span', { 'class': 'total', text: ' ' + count }));
        var jump = h('button', { type: 'button', text: title + ' · ' + count });
        jump.addEventListener('click', function () {
          header.tabIndex = -1;
          header.focus({ preventScroll: true });
          header.scrollIntoView({ block: 'start' });
        });
        add(index, jump);
        add(overview, lane);
      });
      if (index.children.length < 2) index.remove();
      return overview;
    }
    var kinds = new Set(s.cards.map(function (card) { return card.kind; }));
    var category = kinds.size > 1 ? 'Decisions and conclusions' : kinds.has('decision') ? 'Decisions' : 'Conclusions';
    var heading = s.cards.length ? (s.cards.length === 1 ? category.slice(0, -1) : category + ' (' + s.cards.length + ')') :
      s.questionAnswers.length ? 'Recorded answer' + (s.questionAnswers.length > 1 ? 's' : '') :
      M.caseLifecycle === 'Closed' ? 'Case outcome' : M.caseLifecycle === 'Paused' ? 'Investigation paused' : 'Work in progress';
    var section = group(heading, lines);
    if (soloConclusion(s)) {
      section.classList.add('solo');
      section.querySelector('h3').classList.add('sr');
      var question = section.querySelector('.question-ref');
      var label = section.querySelector('.answer .label');
      if (question && label) label.appendChild(question);
    }
    return section;
  }
  function openRow(it) {
    var r = R[it.id];
    if (it.links) {
      // The stalled-blockers line: its heading links to the gap, and each blocker is its own link.
      var parts = [];
      it.links.forEach(function (l, i) { if (i) parts.push(', '); parts.push(h('a', { href: '#' + l.href, text: l.text })); });
      return h('li', { 'class': 'split' }, [h('a', { href: '#' + it.id, 'class': 'row' }, [it.rank ? h('span', { 'class': 'rank', text: it.rank + '.' }) : null,
        h('span', { 'class': 'badges' }, it.tags.map(function (t) { return badge(t, false); })), h('span', { 'class': 'row-title', text: r ? r.short : it.id })]),
        h('p', { 'class': 'row-note' }, ['Blockers: '].concat(parts))]);
    }
    var title = r ? r.short : it.id;
    var a = h('a', { href: '#' + it.id, 'class': 'row' }, [it.rank ? h('span', { 'class': 'rank', text: it.rank + '.' }) : null,
      h('span', { 'class': 'badges' }, it.tags.map(function (t) { return badge(t, false); })),
      h('span', { 'class': 'row-title', text: title }), r && r.handle ? h('span', { 'class': 'handle', text: r.handle }) : null]);
    if (it.note) return h('li', { 'class': 'split' }, [a, h('p', { 'class': 'row-note', text: it.note })]);
    return h('li', null, [a]);
  }
  function summaryView() {
    var s = D.summary;
    var v = h('section', { 'class': 'view summary' });
    add(v, [h('h2', { tabindex: '-1', 'class': 'sr', text: 'Overview' }), findingGroups(s)]);

    // 2. How far to trust it: one aligned list, a row per facet, concerns first. Derived rows carry a
    // numbered superscript; the notes sit once, as footnotes, under the list.
    var t = s.trust;
    if (t && t.rows.length) {
      var sec = h('section', { 'class': 'sgroup trust', 'aria-labelledby': 'g-how-far-to-trust-it' }, [h('h3', { id: 'g-how-far-to-trust-it', 'class': 'sgroup-h', text: 'How far to trust it' }),
        h('ul', { 'class': 'trust' }, t.rows.map(trustRow))]);
      if (t.notes.length) add(sec, h('details', { 'class': 'footnotes', 'data-key': 'trust-notes' }, [h('summary', { text: 'How the viewer derived these labels' }),
        h('ol', null, t.notes.map(function (n, k) { return h('li', null, [h('sup', { text: String(k + 1) }), ' ', n]); }))]));
      add(v, sec);
    }

    // Suggestions from next are work for the investigator, not a request
    // for the reader to approve a decision.
    if (s.open.length) {
      var ranked = s.open.filter(function (it) { return it.tier === 'next'; });
      var rest = s.open.filter(function (it) { return it.tier !== 'next'; });
      var openList = h('ul', { 'class': 'rows compact open' }, ranked.map(openRow));
      if (ranked.length && rest.length) add(openList, h('li', { 'class': 'divider', text: 'Other considerations' }));
      rest.forEach(function (it) { add(openList, openRow(it)); });
      add(v, group('Next steps for the investigator', [h('li', { 'class': 'line', 'data-line': 'open-items' }, [
        ranked.length ? h('p', { 'class': 'label' }, [link('next', 'Suggested steps (' + ranked.length + ')')]) : null, openList])]));
    }
    return v;
  }

  function keyView() {
    var v = h('section', { 'class': 'view' }, [crumbs(null, 'key'), h('h2', { tabindex: '-1', text: 'Status key' }),
      h('p', { 'class': 'intro', text: 'Every status is a word and a shape, never colour alone. Labels for test groups, lessons and gaps are derived by this viewer.' })]);
    var dl = h('dl', { 'class': 'key' });
    Object.keys(ST).forEach(function (k) { add(dl, [h('dt', null, badge(k, false)), h('dd', { text: ST[k][3] })]); });
    add(v, dl);
    add(v, [h('h3', { text: 'Record IDs' }), h('p', { text: 'Each record shows its ID, such as ' + (Object.keys(R).filter(function (k) { return R[k].handle; })[0] || 'obs-a7x') +
      ': its kind and a short hash, unique in the workspace. ' + HANDLE_NOTE })]);
    add(v, h('h3', { text: 'Words used here and in the product' }));
    var w = h('dl', { 'class': 'key' });
    M.words
      .forEach(function (p) { add(w, [h('dt', { text: p[0] }), h('dd', { text: p[1] })]); });
    add(v, w);
    return v;
  }
  function aboutView() {
    return h('section', { 'class': 'view' }, [crumbs(null, 'about'), h('h2', { tabindex: '-1', text: 'About this page' }),
      h('p', { text: 'A read-only view served by investigation web. It reads the case through the same verified reads as the read commands, and it can change nothing.' }),
      h('ul', null, [h('li', { text: 'Read ' + M.generated + ' by ' + M.version + '.' }),
        h('li', null, ['Case snapshot: step ' + M.sequence + ', head ', h('code', { text: M.head })]), h('li', { text: 'Records read: ' + M.records + '.' }),
        h('li', { text: 'Record IDs are the ones the product prints, such as obs-a7x.' })]),
      h('p', null, ['Labels marked ', derivedTag(), ' are worked out by this viewer, not stated by the product: test groups, lesson labels, plain wording of gaps and next steps, links from rejected items to what replaced them when the product names nothing, findings grouped by question, the review sentence on the overview (validated, challenged), short gap headings, the Stalled tag, and Chosen or Not chosen on options.']),
      h('details', { 'class': 'more' }, [h('summary', { text: 'Read commands that print the same records' }), h('ol', { 'class': 'commands' }, M.commands.map(function (c) { return h('li', null, h('code', { text: c })); }))])]);
  }

  // ---- the written report (bn-25cg) ----------------------------------------
  function reportKey(report) { return report.id + '@' + report.revision; }
  function markdownUrl(report) { return 'report.md?at=' + reportKey(report); }
  function evidenceRoute(report, id, revision) {
    return 'report-evidence/' + reportKey(report) + '/' + id + '@' + revision;
  }
  function readReportEvidence(route) {
    return fetch(route, { credentials: 'same-origin', cache: 'no-store' }).then(function (response) {
      return response.ok ? response.json() : null;
    }).catch(function () { return null; });
  }
  function sourceContext(route, index, passage) {
    var summary = h('summary', null, [
      'Read surrounding source lines', passage.place ? h('span', { 'class': 'sr', text: ' for ' + passage.place }) : null
    ]);
    var status = h('p', { role: 'status' });
    var earlier = h('button', { type: 'button', text: 'Earlier lines', 'aria-disabled': 'true' });
    var later = h('button', { type: 'button', text: 'Later lines', 'aria-disabled': 'true' });
    var actions = h('div', { 'class': 'context-pages', hidden: '' }, [earlier, later]);
    var lines = h('pre', { dir: 'auto', hidden: '' });
    var read = h('details', { 'class': 'more source-context' }, [
      summary, status, actions, lines
    ]);
    var page, request;
    function lineRange(span) {
      return span.start === span.end ? 'line ' + span.start : 'lines ' + span.start + '–' + span.end;
    }
    function load(query) {
      page = null;
      earlier.setAttribute('aria-disabled', 'true');
      later.setAttribute('aria-disabled', 'true');
      lines.hidden = true;
      lines.textContent = '';
      status.textContent = 'Reading source context…';
      var pending = readReportEvidence(route + '/context/' + index + query).then(function (got) {
        if (request !== pending || !read.isConnected || !read.open) return;
        if (!got) { status.textContent = 'Source context unavailable.'; return; }
        page = got;
        var artifact = page.artifact.id + ' rev ' + page.artifact.revision;
        var derivative = page.text_derivative;
        status.textContent = 'Source context · ' + artifact +
          (derivative ? ' via ' + derivative.id + ' rev ' + derivative.revision : '') +
          (page.lines ? ' · ' + lineRange(page.lines) : '') + '.' +
          (page.skipped ? ' Skipped ' + lineRange(page.skipped) + ' (over 32 KiB per line).' : '') +
          ' Only the excerpt above carries its recorded verification.';
        earlier.setAttribute('aria-disabled', String(!page.earlier));
        later.setAttribute('aria-disabled', String(!page.later));
        actions.hidden = !page.earlier && !page.later;
        lines.textContent = page.numbered ?? '';
        lines.hidden = !page.lines;
      });
      request = pending;
    }
    read.addEventListener('toggle', function () {
      if (read.open) { load(''); return; }
      request = page = null;
      actions.hidden = lines.hidden = true;
      status.textContent = lines.textContent = '';
    });
    earlier.addEventListener('click', function () { if (page?.earlier) load('?before=' + page.earlier); });
    later.addEventListener('click', function () { if (page?.later) load('?from=' + page.later); });
    return read;
  }
  function evidenceText(entry, route) {
    if (!entry.revision) return h('p', { text: entry.note });
    var source = entry.source;
    var facts = h('div', { 'class': 'evidence-facts' }, [
      entry.statement ? h('p', null, [h('strong', { text: 'Recorded statement: ' }), entry.statement]) : null,
      entry.validity ? h('p', { 'class': 'secondary' }, [
        'Recorded observation validity: ', h('strong', { text: entry.validity }),
        entry.lifecycle ? ' · ' + st(entry.lifecycle)[0] : null,
        source.freshness ? ' · ' + st(source.freshness)[0] + ' at the checked snapshot' : null]) : null,
      source.use && source.use !== 'in_use' ? h('p', { 'class': 'secondary',
        text: 'Current evidentiary use: ' + st(source.use)[0] }) : null,
      source.note ? h('p', { text: source.note }) : null,
      source.source ? h('p', { 'class': 'evidence-source' }, [
        h('strong', { text: 'Source: ' }), h('bdi', { text: source.source }),
        ' · ', h('code', { text: source.source_ref.id }), ' rev ' + source.source_ref.revision,
        ' · ', h('code', { text: source.artifact_ref.id }), ' rev ' + source.artifact_ref.revision]) : null
    ]);
    (source.passages || []).forEach(function (passage, index) {
      var caption = h('figcaption', null, [
        passage.excerpt !== null && passage.place ? h('strong', { text: 'Excerpt: ' + passage.place + ' · ' }) : null,
        passage.selection + ' · ' + passage.selector, h('br'), passage.verification, passage.note ? ' ' + passage.note : null]);
      add(facts, h('figure', null, [caption, passage.excerpt !== null ?
        h('pre', { dir: 'auto', text: passage.excerpt }) : null,
        passage.context ? sourceContext(route, index, passage) : null]));
    });
    if (entry.limits.length) add(facts, h('div', null, [
      h('p', { text: 'Recorded limitations' }),
      h('ul', null, entry.limits.map(function (limit) { return h('li', { text: limit }); }))]));
    var archives = entry.verification_artifacts || [];
    if (archives.length || entry.verification_truncation) {
      add(facts, h('section', null, [
        h('h3', { text: 'Linked measurement artifacts' }),
        entry.verification_truncation ? h('p', { text: entry.verification_truncation }) : null,
        entry.verification_limit ? h('p', { text: entry.verification_limit }) : null,
        archives.length ? h('ul', null, archives.map(function (archive) {
          function exact(ref) { return ref.id + '@' + ref.revision; }
          function words(state) { return state.replaceAll('_', ' '); }
          return h('li', null, [
            h('p', null, [h('code', { text: archive.path.map(exact).join(' → ') }),
              ' · ' + words(archive.kind) + ' (' + words(archive.qualification) +
              '), judged observation revision ' + archive.judged_revision]),
            h('p', null, ['Artifact ', h('code', { text: exact(archive.artifact) }),
              ' · source ', h('code', { text: exact(archive.source) }),
              archive.size_bytes == null ? null : ' · ' + archive.size_bytes + ' bytes']),
            h('p', null, ['Recorded availability: ' + words(archive.recorded_availability) +
              ' · recorded integrity: ' + words(archive.recorded_integrity) +
              ' · current use: ' + words(archive.use_state),
              archive.digest ? [' · digest ', h('code', { text: archive.digest })] : null].flat()),
            !archive.has_text_basis ? h('p', { text: 'No disclosable text derivative.' }) : null,
            archive.bytes_state ? h('p', { text: 'Archive bytes: ' + words(archive.bytes_state) + '.' }) : null,
            archive.read_limit ? h('p', { text: archive.read_limit }) : null,
            ...archive.limits.map(function (limit) { return h('p', { text: 'Judgment limit: ' + limit }); }),
            archive.command ? h('details', { 'class': 'more' }, [
              h('summary', { text: 'Read a digest-bound byte range in the CLI' }),
              copyLine(null, archive.command),
              h('p', { text: 'Continue with the next byte range (end excluded).' })
            ]) : null
          ]);
        })) : null
      ]));
    }
    return facts;
  }
  function currentEvidence(id, entry) {
    var corrections = entry.source.corrections || [];
    if (!entry.current && !corrections.length) return null;
    return h('p', { 'class': 'evidence-update' }, [
      h('strong', { text: 'Current update: ' }),
      entry.current ? [link(id, 'Open revision ' + entry.current), corrections.length ? '. ' : null] : null,
      corrections.length ? 'Correction records: ' : null
    ].flat().concat(corrections.flatMap(function (ref, index) {
      return [index ? ', ' : null, link(ref.id, ref.id)];
    })));
  }
  function reportCitations(art, report) {
    var positions = new Map();
    art.querySelectorAll('a[data-report-cite]').forEach(function (anchor) {
      var id = anchor.hash.slice(1), revision = report.citations[id];
      if (!revision) return;
      var key = reportKey(report) + ':' + anchor.dataset.start;
      var panelId = 'report-passage-' + key;
      // A block panel sits below the citation's paragraph, list item,
      // heading, or table. The button can stay inside the authored sentence.
      var block = anchor.closest('table') || anchor.closest('p, li, h2, h3, h4, h5, h6') || anchor;
      var button = h('button', {
        id: 'report-cite-' + key, type: 'button', 'class': 'report-cite',
        'aria-label': 'Inspect evidence for ' + id + ' (citation ' + anchor.dataset.reportCite + ')',
        'aria-expanded': 'false', 'aria-controls': panelId
      }, [anchor.firstChild, h('span', { 'class': 'cite-arrow', 'aria-hidden': 'true', text: '▾' })]);
      var close = h('button', { id: 'report-close-' + key, type: 'button', 'class': 'close-evidence', text: 'Close evidence',
        'aria-label': 'Close evidence for ' + id });
      var route = evidenceRoute(report, id, revision);
      var status = h('p', { 'class': 'evidence-status', role: 'status' });
      var detail = h('div', { 'class': 'evidence-detail' });
      var panel = h('section', { id: panelId, 'class': 'report-passage', tabindex: '-1',
        'aria-label': 'Evidence for ' + id, hidden: '' }, [
        h('div', { 'class': 'evidence-head' }, [
          h('strong', { text: id + ' · revision ' + revision }), close]),
        status, detail
      ]);
      anchor.replaceWith(button);
      var after = positions.get(block) || (block === anchor ? button : block);
      after.after(panel);
      positions.set(block, panel);
      var request = null;
      button.setCitationOpen = function (open, height) {
        if (open === !panel.hidden) return request;
        button.setAttribute('aria-expanded', String(open));
        panel.hidden = !open;
        // Reserve the previous layout on history return while evidence is read again.
        panel.style.minHeight = open && height ? height + 'px' : '';
        detail.replaceChildren();
        status.textContent = open ? 'Reading evidence…' : '';
        if (!open) { request = null; return null; }
        var pending = readReportEvidence(route).then(function (entry) {
          if (request !== pending || !panel.isConnected) return;
          panel.style.minHeight = '';
          status.textContent = entry ? '' : 'Evidence unavailable.';
          if (entry) {
            add(detail, [evidenceText(entry, route), h('p', { 'class': 'evidence-links' }, h('a', {
              id: 'report-record-' + key, href: '#' + route, 'data-return-citation': button.id,
              text: (entry.kind === 'conclusion' ? 'Open linked evidence' : 'Open full record') + ' · revision ' + revision
            })), currentEvidence(id, entry)]);
          }
        });
        request = pending;
        return pending;
      };
      function closePanel() {
        button.setCitationOpen(false);
        button.focus();
      }
      button.addEventListener('click', function () {
        if (!panel.hidden) { closePanel(); return; }
        button.citationTop = button.getBoundingClientRect().top;
        button.setCitationOpen(true);
        panel.focus();
      });
      close.addEventListener('click', closePanel);
      function escapePanel(ev) {
        if (ev.key === 'Escape' && !panel.hidden) { ev.preventDefault(); closePanel(); }
      }
      panel.addEventListener('keydown', escapePanel);
      button.addEventListener('keydown', escapePanel);
    });
  }
  function reportObservationView(route) {
    var result = h('div', { 'class': 'evidence-detail', 'aria-busy': 'true' });
    var id = route.split('/')[2].split('@')[0];
    var kind = id.startsWith('obs-') ? 'Observation' : 'Conclusion';
    var title = h('h2', { tabindex: '-1', text: kind + ' cited in the report' });
    var node = h('article', { 'class': 'view record report-passage' }, [
      crumbs('evidence', kind),
      title, result
    ]);
    readReportEvidence(route).then(function (entry) {
      result.setAttribute('aria-busy', 'false');
      if (!node.isConnected) return;
      if (!entry) { add(result, h('p', { role: 'status', text: 'Evidence unavailable.' })); return; }
      title.before(h('p', { 'class': 'kicker', text: id + ' · revision ' + entry.revision + ' · checked at step ' + entry.snapshot }));
      add(result, [
        evidenceText(entry, route),
        entry.method ? h('p', null, [h('strong', { text: 'How it was read: ' }), entry.method]) : null,
        entry.source.digest ? h('p', { 'class': 'secondary' }, ['Artifact digest: ', h('code', { text: entry.source.digest })]) : null,
        entry.source.source_ref ? h('p', null, link(entry.source.source_ref.id, 'View the source record')) : null,
        h('details', { 'class': 'more' }, [h('summary', { text: 'Read this revision in the CLI' }),
          copyLine(null, entry.command)]),
        currentEvidence(id, entry),
        !entry.current ? h('p', null, link(id, 'View record in the current case')) : null
      ]);
    });
    return node;
  }
  function reportView() {
    var P = D.report || {};
    var v = h('section', { 'class': 'view report' });
    add(v, h('p', { 'class': 'browse' }, [link('summary', 'View current findings and open questions')]));
    if (!P.present) {
      add(v, [h('h2', { tabindex: '-1', text: 'No report has been submitted yet' }),
        h('p', { 'class': 'intro', text: 'This case has no submitted report for the ' + (P.audience || 'internal') + ' audience. ' +
          'The report a person reads is written by the agent, checked with report check, and submitted with report submit.' })]);
      if (P.reason) add(v, h('p', { text: P.reason }));
      if (P.steps && P.steps.length) {
        add(v, h('div', { 'class': 'group' }, [h('h3', { text: 'What the case still lacks for a final report' }),
          h('ol', null, P.steps.map(function (st) { return h('li', { text: st.summary }); }))]));
      } else if (P.lead === 'no_answer') {
        add(v, h('p', { 'class': 'secondary', text: 'No answer is recorded yet, so there is nothing to write up.' }));
      }
      add(v, h('p', { 'class': 'secondary', text: 'To start one, run the outline command and write each slot in your own words:' }));
      add(v, copyLine(null, 'investigation report draft'));
      return v;
    }
    var reasons = P.needs_review && P.reasons ? P.reasons : [];
    var status = P.stance === 'final' ? 'Final report' : 'Draft report';
    add(v, h('div', { 'class': 'banner-box', 'data-needs-review': P.needs_review ? 'yes' : 'no' }, [
      h('p', null, [h('strong', { text: status }),
        P.needs_review ? ' · Needs review. The case has changed since the last check.' : ' · ' + P.check]),
      reasons.length ? h('details', { 'class': 'more' }, [
        h('summary', { text: 'What changed (' + reasons.length + ')' }),
        h('ul', null, reasons.map(function (r) { return h('li', { text: r }); }))]) : null,
      (P.warnings && P.warnings.length) ? h('a', { href: '#report-warnings', 'class': 'jump-warnings', text: P.warnings.length + (P.warnings.length === 1 ? ' warning' : ' warnings') }) : null,
      h('details', { 'class': 'more' }, [h('summary', { text: 'Report details and Markdown' }),
        P.summary ? h('p', { 'class': 'secondary', text: P.summary }) : null,
        P.needs_review ? h('p', { 'class': 'secondary', text: P.check }) : null,
        h('p', { 'class': 'secondary' }, [h('code', { text: P.id }), ' revision ' + P.revision + ', digest ', h('code', { text: P.digest || '' })]),
        h('p', { 'class': 'actions' }, [h('button', { type: 'button', 'class': 'copy-md', text: 'Copy as Markdown' }),
          h('a', { href: markdownUrl(P), text: 'Open the Markdown' })])])]));
    var art = h('article', { id: 'report-text' });
    // Parsed inertly (DOMParser runs no script and loads nothing), then moved in.
    // Importing clones nodes. Iterate the source once without waiting for it to empty.
    try {
      var parsed = new DOMParser().parseFromString(P.html || '', 'text/html');
      if (!parsed.body.textContent.trim()) throw new Error('Empty report');
      parsed.body.childNodes.forEach(function (child) {
        art.appendChild(document.importNode(child, true));
      });
    } catch (_) {
      add(v, [h('h2', { tabindex: '-1', text: 'The report could not be displayed' }),
        h('a', { href: '#summary', text: 'Read the case summary' })]);
      return v;
    }
    reportCitations(art, P);
    var first = art.querySelector('h2');
    if (first) {
      first.setAttribute('tabindex', '-1');
      // The case title already heads the page. Preserve the report's heading
      // for keyboard navigation and leave the submitted Markdown untouched.
      if (first.textContent.trim() === M.title.trim()) first.classList.add('sr');
    }
    add(v, art);
    if (P.warnings && P.warnings.length) {
      add(v, h('section', { id: 'report-warnings', 'class': 'group' }, [h('h3', { text: 'Warnings of the check' }),
        h('ul', null, P.warnings.map(function (w) { return h('li', { text: (w.line ? 'line ' + w.line + ': ' : '') + (w.warning || '') }); }))]));
    }
    return v;
  }

  // ---- shell and routing -------------------------------------------------
  var SIDEBAR = Object.keys(S);
  var view = h('main', { id: 'view' });

  // ---- status tooltips: one floating box for every [data-tip] ------------
  var tip = h('div', { id: 'tip', role: 'tooltip', hidden: '' });
  document.body.appendChild(tip);
  var tipFor = null;
  function showTip(el) {
    tipFor = el;
    tip.textContent = '';
    add(tip, [h('strong', { text: el.getAttribute('data-tip-title') || '' }), h('span', { text: el.getAttribute('data-tip') })]);
    tip.style.left = '0px'; tip.style.top = '0px';
    tip.hidden = false;
    var r = el.getBoundingClientRect(), w = tip.offsetWidth, ht = tip.offsetHeight, vw = document.documentElement.clientWidth;
    var x = Math.max(8, Math.min(r.left, vw - w - 8));
    var y = r.bottom + 6;
    if (y + ht > window.innerHeight - 8 && r.top - ht - 6 > 8) y = r.top - ht - 6;
    tip.style.left = x + 'px'; tip.style.top = y + 'px';
  }
  function hideTip() { tipFor = null; tip.hidden = true; }
  function tipTarget(ev) { return ev.target && ev.target.closest ? ev.target.closest('[data-tip]') : null; }
  document.addEventListener('mouseover', function (ev) { var el = tipTarget(ev); if (el) { if (el !== tipFor) showTip(el); } else if (tipFor) hideTip(); });
  document.addEventListener('focusin', function (ev) { var el = tipTarget(ev); if (el) showTip(el); else if (tipFor) hideTip(); });
  document.addEventListener('focusout', hideTip);
  document.addEventListener('scroll', hideTip, true);

  // ---- search: every word must appear in a record's title, handle, ID, status or text
  var query = '';
  var searchInput = h('input', { id: 'case-search', type: 'search', placeholder: 'Search records', autocomplete: 'off', spellcheck: 'false', 'aria-label': 'Search all records' });
  var searchBox = h('div', { 'class': 'search', role: 'search' }, [searchInput, h('kbd', { 'aria-hidden': 'true', text: '/' })]);
  var INDEX = null;
  var TEXT_KEYS = ['h', 'v', 'lead', 'role', 'note', 'why', 'applies', 'limits', 'what', 'cols', 'rows', 'diff', 'rests'];
  function flat(x, out) {
    if (x === null || x === undefined) return;
    if (typeof x === 'string') { if (x) out.push(x); return; }
    if (Array.isArray(x)) { x.forEach(function (y) { flat(y, out); }); return; }
    if (typeof x === 'object') TEXT_KEYS.forEach(function (k) { flat(x[k], out); });
  }
  function buildIndex() {
    INDEX = Object.keys(R).map(function (id) {
      var r = R[id], body = [];
      flat(r.blocks, body);
      if (r.excerpt) { [r.excerpt].concat(r.excerpt.more || []).forEach(function (x) { flat(x.text, body); flat(x.srcTitle, body); }); }
      var labels = (r.badges || []).map(function (b) { return st(b)[0]; });
      return { id: id, title: r.title.toLowerCase(), head: [r.kind, r.handle || '', r.rid || ''].concat(labels).join(' | ').toLowerCase(),
        body: body, lower: body.map(function (s) { return s.toLowerCase(); }) };
    });
  }
  function search(q) {
    if (!INDEX) buildIndex();
    var terms = q.toLowerCase().split(' ').filter(Boolean);
    var hits = [];
    INDEX.forEach(function (e) {
      var score = 0, piece = null;
      for (var i = 0; i < terms.length; i++) {
        var t = terms[i];
        if (e.title.indexOf(t) >= 0) { score += 3; continue; }
        if (e.head.indexOf(t) >= 0) { score += 2; continue; }
        var p = null;
        for (var j = 0; j < e.lower.length; j++) if (e.lower[j].indexOf(t) >= 0) { p = e.body[j]; break; }
        if (p === null) return;
        score += 1;
        if (piece === null) piece = p;
      }
      hits.push({ id: e.id, score: score, piece: piece });
    });
    hits.sort(function (a, b) { return b.score - a.score; });
    return { terms: terms, hits: hits };
  }
  function snippet(piece, terms) {
    var low = piece.toLowerCase(), at = piece.length;
    terms.forEach(function (t) { var k = low.indexOf(t); if (k >= 0 && k < at) at = k; });
    var from = Math.max(0, at - 60), to = Math.min(piece.length, at + 140);
    return (from > 0 ? '...' : '') + piece.slice(from, to) + (to < piece.length ? '...' : '');
  }
  function marked(text, terms, cls) {
    var out = h('span', { 'class': cls });
    var low = text.toLowerCase(), i = 0;
    while (i < text.length) {
      var at = -1, len = 0;
      terms.forEach(function (t) { var k = low.indexOf(t, i); if (k >= 0 && (at < 0 || k < at)) { at = k; len = t.length; } });
      if (at < 0) { add(out, text.slice(i)); break; }
      if (at > i) add(out, text.slice(i, at));
      add(out, h('mark', { text: text.slice(at, at + len) }));
      i = at + len;
    }
    return out;
  }
  function showSearch() {
    var res = search(query), n = res.hits.length;
    var v = h('section', { 'class': 'view results' });
    add(v, [h('p', { 'class': 'kicker', text: 'Search' }),
      h('h2', { tabindex: '-1' }, [n + (n === 1 ? ' record matches ' : ' records match '), h('q', { text: query })])]);
    if (!n) add(v, h('p', { 'class': 'intro', text: 'Nothing matches. Search looks at titles, handles, IDs, statuses and the text of every record, and every word has to appear.' }));
    else add(v, h('ul', { 'class': 'rows' }, res.hits.map(function (x) {
      var r = R[x.id];
      var a = h('a', { href: '#' + x.id, 'class': 'row' }, [marked(r.title, res.terms, 'row-title'), badges(x.id, false),
        h('span', { 'class': 'kind', text: r.kind }), r.handle ? h('span', { 'class': 'handle', text: r.handle }) : null]);
      return h('li', null, [a, x.piece ? add(h('p', { 'class': 'row-note' }), marked(snippet(x.piece, res.terms), res.terms, null)) : null]);
    })));
    view.textContent = '';
    view.appendChild(v);
    document.title = 'Search: ' + query;
    if (side) Array.prototype.forEach.call(side.querySelectorAll('a'), function (a) { a.removeAttribute('aria-current'); });
  }
  function clearSearch() { query = ''; searchInput.value = ''; }
  searchInput.addEventListener('input', function () { query = searchInput.value.trim(); render(true); });
  searchInput.addEventListener('keydown', function (ev) {
    if (ev.key === 'Escape') { clearSearch(); render(true); searchInput.blur(); }
    else if (ev.key === 'Enter') { var first = view.querySelector('.results a.row'); if (first) { ev.preventDefault(); first.click(); } }
  });
  document.addEventListener('keydown', function (ev) {
    if (ev.key === 'Escape') hideTip();
    if (ev.key === '/' && !ev.metaKey && !ev.ctrlKey && !ev.altKey && !/^(INPUT|TEXTAREA|SELECT)$/.test(ev.target.tagName || '')) {
      ev.preventDefault(); searchInput.focus(); searchInput.select();
    }
  });
  var side = null;
  // Journal time describes the records. The connection has its own state.
  var liveBox = h('span', { 'class': 'live', id: 'live', 'data-state': 'live' });
  var phase = h('span', { 'class': 'case-phase' });
  var recorded = h('time');
  function updateCaseStatus() {
    var closure = M.caseLifecycle === 'Closed' && D.summary.closure;
    phase.textContent = M.casePhase ? M.casePhase + (M.caseLifecycle && !M.casePhase.startsWith(M.caseLifecycle) ? ' · ' + M.caseLifecycle : '') +
      (closure ? ' · ' + closure.replace(/_/g, ' ') : '') : '';
    window.caseTime(recorded, M.caseChanged);
  }
  updateCaseStatus();
  setInterval(updateCaseStatus, 60000);
  var announcer = h('p', { 'class': 'sr', role: 'status', 'aria-live': 'polite' });
  var banner = h('div', { 'class': 'stale-banner', id: 'stale-banner', hidden: '' });
  function currentGuide() {
    var note = document.getElementById('guide-note');
    return note && note.dataset.head === M.head ? note : null;
  }
  function caseTitle() {
    var heading = currentGuide()?.dataset.heading;
    if (heading) return heading;
    var question = D.summary.question;
    return question && M.title.endsWith('…') && repeatsTitle(question) ? question : M.title;
  }
  var titleLink = h('a', { href: '#overview', text: caseTitle() });
  var allCases = app.hasAttribute('data-single-case') ? null : h('a', { href: '/cases/', text: '← All cases' });
  add(app, h('header', { 'class': 'top case-head' }, [
    h('p', { 'class': 'context' }, [allCases, h('span', { 'class': 'handle', text: M.case }), 'Read only']),
    h('h1', { 'class': caseTitle().length > 110 ? 'long-question' : '' }, titleLink), h('div', { 'class': 'journal' }, [liveBox, phase, recorded]), searchBox]));
  add(app, [banner, announcer]);

  function sideList() {
    var routes = [['overview', 'Overview'], ['conclusions', 'Findings'], ['evidence', 'Evidence'],
      ['history', 'History'], ['records', 'Records']];
    return h('ul', null, routes.map(function (route) {
      var name = route[0];
      var count = name === 'evidence' && S.evidence.count;
      return h('li', { 'class': name === 'records' ? 'minor' : null },
        h('a', { href: '#' + name, 'data-section': name }, [route[1],
          count ? h('span', { 'class': 'n', text: count }) : null]));
    }));
  }
  side = h('nav', { 'class': 'side', 'aria-label': 'Sections' }, sideList());
  add(app, h('div', { 'class': 'layout' }, [side, view]));

  // Keep every original record route accessible, including empty categories.
  function recordsView() {
    var v = h('section', { 'class': 'view directory' }, [
      h('h2', { tabindex: '-1', text: 'Records' })]);
    var available = [], empty = [];
    SIDEBAR.forEach(function (name) {
      var s = S[name];
      var hasRows = s.groups.some(function (g) { return g.rows.length; });
      var count = s.count ? h('span', { 'class': 'count', text: ' (' + s.count + ')' }) : null;
      var item = h('li', null, [h('a', { href: '#' + name }, [s.name, count])]);
      (hasRows || s.matrix || s.stop || (s.audit && s.audit.length) ? available : empty).push(item);
    });
    add(v, [h('ul', { 'class': 'directory-links' }, available),
      empty.length ? h('details', { 'class': 'more' }, [h('summary', { text: 'Empty sections (' + empty.length + ')' }),
        h('ul', { 'class': 'directory-links' }, empty)]) : null,
      h('h3', { text: 'About this case' }),
      h('ul', { 'class': 'directory-links' }, [
        h('li', null, link('report', D.report && D.report.present ? 'Written report' : 'Report preparation')),
        h('li', null, link('key', 'Status key')), h('li', null, link('about', 'Snapshot and commands'))])]);
    return v;
  }

  function historyView() {
    var v = h('section', { 'class': 'view history' }, [
      h('h2', { tabindex: '-1', text: 'History' }),
      h('p', { 'class': 'intro', text: 'Latest revision of each record, newest journal step first.' })]);
    var ids = Object.keys(R).filter(function (id) { return R[id].step; })
      .sort(function (a, b) { return R[b].step - R[a].step; });
    var list = h('ol', { 'class': 'rows history-list' });
    ids.forEach(function (id) {
      var r = R[id];
      var when = r.recorded ? String(r.recorded).replace('T', ' ').replace(/\.\d+Z$/, 'Z') : '';
      add(list, h('li', null, [h('p', { 'class': 'kicker', text: [when, r.kind, r.rev ? 'rev ' + r.rev : ''].filter(Boolean).join(' · ') }),
        h('a', { href: '#' + id }, r.short), ' ', badges(id, false)]));
    });
    add(v, ids.length ? list : h('p', { text: 'No dated records yet.' }));
    return v;
  }

  // Page-local jumps leave the record route and browser history intact.
  // Every finding gets its own stop, including those without a question.
  function contents(node) {
    var stops = [];
    function stop(el, title) {
      if (el && title) stops.push({ el: el, title: title });
    }
    var answers = node.querySelectorAll('[data-answer]');
    if (node.classList.contains('summary')) {
      node.querySelectorAll('.sgroup').forEach(function (section) {
        var items = section.querySelectorAll('[data-answer]');
        if (items.length < 2) stop(section, section.querySelector('h3').textContent);
        else items.forEach(function (item) {
          var title = item.querySelector('.answer-heading');
          var question = !item.previousElementSibling && item.parentNode.parentNode.querySelector('.finding-question a');
          stop(question ? question.parentNode : item, title?.textContent || (question ? question.textContent : R[item.dataset.answer].short));
        });
        section.querySelectorAll('.line > .label > a[href="#conclusions"], .line > .label > a[href="#comparisons"]').forEach(function (a) {
          stop(a.closest('li'), a.textContent);
        });
      });
    } else {
      node.querySelectorAll('#report-text :is(h2,h3,h4):not(.sr), #report-warnings > h3, .block > h3, .group > h3').forEach(function (el) {
        if (!el.closest('details')) stop(el, el.childNodes[0]?.textContent.trim());
      });
    }
    if (stops.length < 2 || (answers.length < 2 && stops.length < 3 && !node.classList.contains('report'))) return;
    stops.unshift({ el: app, title: 'Top of case' });
    var menu = h('details', { 'data-key': 'case-contents' }, [h('summary', { text: 'On this page' })]);
    var list = h('ol');
    var position = h('span', { 'class': 'position' });
    var nav = h('nav', { 'class': 'contents', 'aria-label': 'On this page' });
    var jumped = null;
    function jump(i) {
      menu.open = false;
      var el = stops[i].el;
      el.setAttribute('tabindex', '-1');
      el.focus({ preventScroll: true });
      el.scrollIntoView({ block: 'start' });
      jumped = { y: scrollY, index: i };
      update();
    }
    stops.forEach(function (s, i) {
      var button = h('button', { type: 'button', text: s.title });
      button.addEventListener('click', function () { jump(i); });
      add(list, h('li', null, button));
    });
    add(menu, list);
    menu.addEventListener('keydown', function (ev) {
      if (ev.key === 'Escape') { menu.open = false; menu.firstChild.focus(); }
    });
    menu.addEventListener('focusout', function (ev) {
      if (!menu.contains(ev.relatedTarget)) menu.open = false;
    });
    var prev = h('button', { type: 'button', text: '↑', 'aria-label': 'Previous section' });
    var next = h('button', { type: 'button', text: '↓', 'aria-label': 'Next section' });
    var index = 0;
    menu.addEventListener('toggle', function () {
      if (menu.open) list.scrollTop = list.children[index].offsetTop - list.clientHeight / 3;
    });
    prev.addEventListener('click', function () { jump(Math.max(0, index - 1)); });
    next.addEventListener('click', function () { jump(Math.min(stops.length - 1, index + 1)); });
    add(nav, [menu, position, prev, next]);
    node.prepend(nav);
    function update() {
      var edge = nav.getBoundingClientRect().bottom + 24;
      var active = 0;
      for (var i = 1; i < stops.length; i++) {
        if (stops[i].el.getBoundingClientRect().top > edge) break;
        active = i;
      }
      if (scrollY > 0 && innerHeight + scrollY >= document.documentElement.scrollHeight - 2) active = stops.length - 1;
      if (jumped && scrollY === jumped.y) active = jumped.index;
      else jumped = null;
      if (active === index && position.textContent) return;
      list.children[index].removeAttribute('aria-current');
      index = active;
      list.children[index].setAttribute('aria-current', 'location');
      position.textContent = (active + 1) + ' / ' + stops.length + ' · ' + stops[active].title;
      prev.disabled = !active;
      next.disabled = active === stops.length - 1;
    }
    nav.updatePosition = update;
    requestAnimationFrame(update);
  }
  function trackSection() { view.querySelector('nav.contents')?.updatePosition(); }
  window.addEventListener('scroll', trackSection, { passive: true });
  window.addEventListener('resize', trackSection);
  view.addEventListener('toggle', trackSection, true);

  function sinceVisit(node) {
    var delta = visits?.compare(D);
    if (!delta?.changes.length || node.querySelector('.since-visit')) return;
    var changes = delta.changes;
    var panel = h('details', { 'class': 'since-visit', 'data-key': 'since-visit' }, [
      h('summary', null, ['Since your last visit (' + changes.length + ')',
        h('span', { text: ' · ' + changes[0].label })]),
      h('ul', null, changes.map(function (change) {
        return h('li', null, [h('strong', { text: change.label + ' · ' }), link(change.id)]);
      })),
      h('p', { text: 'Compared with step ' + delta.sequence + ' last seen in this browser.' })]);
    var menu = node.querySelector('nav.contents');
    if (menu) menu.after(panel); else node.prepend(panel);
  }

  document.addEventListener('visibilitychange', function () {
    // A live update may have repainted an existing panel in a hidden tab.
    // Remember that snapshot only once the reader comes back to the page.
    var node = view.querySelector('.view.summary, .view.report');
    if (node && !document.hidden && !query && location.hash !== '#report-warnings') sinceVisit(node);
  });

  // initial: the first layout; false: after navigation (focus the heading); 'keep': a live
  // update, which keeps the scroll position and the focus.
  function render(initial) {
    hideTip();
    if (query) { showSearch(); return; }
    var name = location.hash.slice(1) || 'overview';
    if (name === 'overview') name = D.report && D.report.present ? 'report' : 'summary';
    var node, title, section;
    if (name === 'report' || name === 'report-warnings') { node = reportView(); title = 'Report'; section = 'report'; }
    else if (name === 'records') { node = recordsView(); title = 'Records'; section = 'records'; }
    else if (name === 'history') { node = historyView(); title = 'History'; section = 'history'; }
    else if (/^report-evidence\/rpt-[a-z0-9]+@\d+\/(?:obs|concl)-[a-z0-9]+@\d+$/.test(name)) {
      node = reportObservationView(name); title = 'Cited observation'; section = 'evidence';
    }
    else if (Object.hasOwn(R, name)) { node = recordView(name); title = R[name].short; section = R[name].section; }
    else if (Object.hasOwn(S, name)) { node = sectionView(name); title = S[name].name; section = name; }
    else if (name === 'key') { node = keyView(); title = 'Status key'; section = 'key'; }
    else if (name === 'about') { node = aboutView(); title = 'About'; section = 'about'; }
    else { node = summaryView(); title = 'Summary'; section = 'summary'; }
    var note = currentGuide();
    if (note && (name === 'summary' || name === 'report' || name === 'report-warnings')) {
      node.prepend(guideIntro(note, section === 'summary'));
    }
    if (section === 'summary' && D.report && D.report.present) {
      node.prepend(h('p', { 'class': 'browse' }, link('report', 'Read the submitted report')));
    }
    if (section === 'summary' || name === 'report') sinceVisit(node);
    contents(node);
    view.textContent = '';
    view.appendChild(node);
    document.title = title + ' · ' + caseTitle();
    if (side) {
      if (section === 'summary' || section === 'report') section = 'overview';
      if (!['overview', 'conclusions', 'history', 'evidence'].includes(section)) section = 'records';
      Array.prototype.forEach.call(side.querySelectorAll('a'), function (a) {
        if (a.getAttribute('data-section') === section) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current');
      });
    }
    if (initial === 'keep') return;
    var warnings = name === 'report-warnings' && document.getElementById('report-warnings');
    if (warnings) {
      warnings.setAttribute('tabindex', '-1');
      warnings.focus({ preventScroll: true });
      warnings.scrollIntoView({ block: 'center' });
      return;
    }
    window.scrollTo(0, 0);
    if (!initial) { var hd = node.querySelector('h2'); if (hd) hd.focus({ preventScroll: true }); }
  }
  // Save the reading position on the entry we are leaving. A repeated route
  // may be visited from different evidence links, each with its own position.
  document.addEventListener('click', function (ev) {
    var a = ev.target.closest('a[href^="#"]');
    if (!a || ev.defaultPrevented || ev.ctrlKey || ev.metaKey || ev.shiftKey || ev.altKey) return;
    var opened = [], passages = {};
    disclosures(function (key, open, _, button) {
      if (!open) return;
      opened.push(key);
      if (button) {
        var panel = document.getElementById(button.getAttribute('aria-controls'));
        passages[key] = { top: button.citationTop, height: panel.getBoundingClientRect().height };
      }
    });
    // A source can appear both in the guide and under its finding. Return
    // keyboard focus to the exact link, only on the same version of the case.
    // A pinned record's link can sit far below the point where reading stopped.
    // Keep the position from before opening the inline passage.
    var origin = { head: M.head, href: a.hash, index: Array.from(view.querySelectorAll('a')).indexOf(a),
      citation: a.dataset.returnCitation };
    history.replaceState({ depth: navCount, y: window.scrollY, opened: opened, passages: passages,
      query: query, origin: origin }, '');
  });
  window.addEventListener('hashchange', function () {
    var saved = history.state;
    navCount = saved ? saved.depth : navCount + 1;
    if (!saved) history.replaceState({ depth: navCount }, '');
    query = searchInput.value = saved?.query || '';
    render(false);
    if (saved && saved.opened) {
      disclosures(function (key, _, set, button) {
        var passage = saved.passages?.[key];
        if (passage) button.citationTop = passage.top;
        set(saved.opened.includes(key), passage?.height);
      });
      var citation = saved.origin?.citation;
      var button = citation && document.getElementById(citation);
      if (button) {
        button.focus({ preventScroll: true });
        var rect = button.getBoundingClientRect();
        var top = button.citationTop;
        // If the viewport changed while away, keep the full button in view.
        if (!(top >= 0 && top + rect.height <= window.innerHeight)) top = window.innerHeight / 2;
        window.scrollTo(0, window.scrollY + rect.top - top);
        return;
      }
      if (saved.origin && saved.origin.head === M.head) {
        var origin = view.querySelectorAll('a')[saved.origin.index];
        if (origin && origin.hash === saved.origin.href) origin.focus({ preventScroll: true });
      }
      window.scrollTo(0, saved.y);
    }
  });
  render(true);

  document.addEventListener('click', function (ev) {
    var hop = query ? ev.target.closest('a[href^="#"]') : null;
    if (hop) { clearSearch(); if (hop.getAttribute('href') === location.hash) render(false); return; }
    var back = ev.target.closest('button.back');
    if (back) { if (navCount > 0) history.back(); else location.hash = 'overview'; return; }
    var md = ev.target.closest('button.copy-md');
    if (md) {
      var say = function (word) { md.textContent = word; setTimeout(function () { md.textContent = 'Copy as Markdown'; }, 1500); };
      fetch(markdownUrl(D.report), { credentials: 'same-origin', cache: 'no-store' }).then(function (r) { if (!r.ok) throw new Error(String(r.status)); return r.text(); }).then(function (text) {
        var viaFallback = function () {
          var a = document.createElement('textarea'); a.value = text; document.body.appendChild(a); a.select();
          try { document.execCommand('copy'); say('Copied'); } catch (e) { say('Copy failed'); } a.remove();
        };
        if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(text).then(function () { say('Copied'); }, viaFallback); else viaFallback();
      }, function () { say('Copy failed'); });
      return;
    }
    var b = ev.target.closest('button.copy');
    if (!b) return;
    var t = b.getAttribute('data-copy');
    function done() { b.textContent = 'Copied'; setTimeout(function () { b.textContent = 'Copy'; }, 1500); }
    function fallback() {
      var a = document.createElement('textarea'); a.value = t; document.body.appendChild(a); a.select();
      try { document.execCommand('copy'); done(); } catch (e) { /* nothing to do */ } a.remove();
    }
    if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(t).then(done, fallback); else fallback();
  });

  // ---- live updates --------------------------------------------------------
  var FRESH_MS = 3600;
  var state = 'live', since = Date.now(), source = null, fetching = false, again = false, retryTimer = null;
  function ago(ms) {
    var s = Math.max(0, Math.round(ms / 1000));
    if (s < 60) return s + ' s ago';
    if (s < 3600) return Math.floor(s / 60) + ' min ago';
    return Math.floor(s / 3600) + ' h ago';
  }
  function tick() {
    var when = ago(Date.now() - since);
    liveBox.setAttribute('data-state', state);
    liveBox.textContent = '';
    if (state === 'live') {
      add(liveBox, [h('span', { 'class': 'glyph', 'aria-hidden': 'true', text: '\u25cf' }), ' Live · connected']);
      liveBox.title = 'This page updates when the case changes.';
    } else {
      add(liveBox, [h('span', { 'class': 'glyph', 'aria-hidden': 'true', text: '\u25cb' }), state === 'closed' ? ' Disconnected \u00b7 ' : ' Disconnected, retrying \u00b7 ',
        h('span', { 'class': 'when', text: 'last refresh ' + when + ', may be out of date' })]);
      liveBox.title = 'This page cannot reach the viewer, so what it shows may be out of date.';
    }
  }
  function setState(next) {
    if (next === state) return;
    var was = state;
    state = next;
    document.body.classList.toggle('is-stale', state !== 'live');
    banner.hidden = state === 'live';
    banner.textContent = '';
    if (state === 'lost') {
      add(banner, [h('strong', { text: 'Disconnected from the viewer, retrying. ' }), 'This page may be out of date: it shows the case as it was at its last update.']);
      announcer.textContent = 'Disconnected from the viewer; retrying. The page may be out of date.';
    } else if (state === 'closed') {
      add(banner, [h('strong', { text: 'Disconnected from the viewer. ' }), 'This page may be out of date. If the viewer was stopped, start investigation web again and open the URL it prints.']);
      announcer.textContent = 'Disconnected from the viewer. The page may be out of date.';
    } else if (was !== 'live') {
      announcer.textContent = 'Reconnected; the page is up to date.';
    }
    tick();
  }
  setInterval(function () { if (state !== 'live') tick(); }, 1000);
  tick();

  // Disclosures by their summary's words (counts ignored) and their place among equals.
  function disclosures(each) {
    var seen = {};
    Array.prototype.forEach.call(view.querySelectorAll('details'), function (d) {
      var s = d.querySelector('summary');
      var owner = d.closest('.basis');
      var k = d.dataset.key || ((owner ? owner.dataset.key + ':' : '') + (s ? s.textContent : '').replace(/[0-9]+/g, '#'));
      seen[k] = (seen[k] || 0) + 1;
      each(k + '\u0000' + seen[k], d.open, function (open) { d.open = open; });
    });
    view.querySelectorAll('button.report-cite').forEach(function (button) {
      each(button.id, button.getAttribute('aria-expanded') === 'true', button.setCitationOpen, button);
    });
  }
  function sig(r) { return [r.rev, (r.badges || []).join(','), r.title, r.subtitle].join('|'); }
  function sideCounts() {
    var out = {};
    SIDEBAR.forEach(function (n) { if (S[n] && S[n].count !== undefined) out[n] = S[n].count; });
    return out;
  }
  function tag(el, word) {
    el.classList.add('fresh');
    el.setAttribute('data-fresh', word.toLowerCase());
    add(el, h('span', { 'class': 'fresh-tag', text: word }));
  }
  // Mark what this update added or changed, then let the marks fade.
  function markFresh(fresh, counts) {
    var marked = 0;
    Object.keys(fresh).forEach(function (id) {
      var word = fresh[id] === 'new' ? 'New' : 'Changed';
      Array.prototype.forEach.call(view.querySelectorAll('a[href="#' + CSS.escape(id) + '"]'), function (a) {
        if (a.closest('.crumbs')) return;
        tag(a.classList.contains('row') || a.classList.contains('line-link') ? a : (a.closest('li') || a), word);
        marked++;
      });
    });
    var here = location.hash.slice(1);
    if (fresh[here] && !query) { var hd = view.querySelector('h2'); if (hd) { tag(hd, fresh[here] === 'new' ? 'New' : 'Changed'); marked++; } }
    var now = sideCounts();
    Object.keys(now).forEach(function (n) {
      if (counts[n] === now[n]) return;
      var a = side.querySelector('a[data-section="' + n + '"]');
      if (a) { a.classList.add('fresh'); a.setAttribute('data-fresh', 'changed'); }
    });
    setTimeout(function () {
      Array.prototype.forEach.call(document.querySelectorAll('.fresh'), function (el) { el.classList.remove('fresh'); el.removeAttribute('data-fresh'); });
      Array.prototype.forEach.call(document.querySelectorAll('.fresh-tag'), function (el) { el.remove(); });
    }, FRESH_MS);
    return marked;
  }
  // Lay out a new version in place.
  function apply(got) {
    var oldR = R, counts = sideCounts(), y = window.scrollY, opened = {}, citationTops = {};
    var focused = document.activeElement.closest('.report-cite, .report-passage')
      && (document.activeElement.id || document.activeElement.closest('.report-passage')?.id);
    disclosures(function (key, open, _, button) {
      if (!open) return;
      opened[key] = true;
      if (button) citationTops[key] = button.citationTop;
    });
    var oldReport = D.report && D.report.present ? D.report.id + '@' + D.report.revision : '';
    D = got.view; R = D.records; S = D.sections; M = D.meta;
    ST = {};
    D.status.forEach(function (s) { ST[s[0]] = s.slice(1); });
    INDEX = null;
    version = got.version;
    since = Date.now();
    titleLink.textContent = caseTitle();
    titleLink.parentNode.classList.toggle('long-question', titleLink.textContent.length > 110);
    updateCaseStatus();
    SIDEBAR = Object.keys(S);
    side.replaceChild(sideList(), side.firstChild);
    render('keep');
    var pending = [];
    disclosures(function (key, _, set, button) {
      if (!opened[key]) return;
      if (button) button.citationTop = citationTops[key];
      pending.push(set(true));
    });
    if (focused) document.getElementById(focused)?.focus({ preventScroll: true });
    window.scrollTo(window.scrollX, y);
    if (pending.some(Boolean)) {
      var repainted = view.firstChild;
      Promise.all(pending).then(function () {
        if (!repainted.isConnected) return;
        if (focused && document.activeElement === document.body) {
          document.getElementById(focused)?.focus({ preventScroll: true });
        }
        window.scrollTo(window.scrollX, y);
      });
    }
    var fresh = {}, added = 0, changed = 0;
    Object.keys(R).forEach(function (id) {
      if (!oldR[id]) { fresh[id] = 'new'; added++; } else if (sig(oldR[id]) !== sig(R[id])) { fresh[id] = 'changed'; changed++; }
    });
    markFresh(fresh, counts);
    app.setAttribute('data-version', String(version));
    var newReport = D.report && D.report.present ? D.report.id + '@' + D.report.revision : '';
    if (newReport !== oldReport && newReport) {
      var rl = side.querySelector('a[data-section="overview"]');
      if (rl) { rl.classList.add('fresh'); rl.setAttribute('data-fresh', 'changed'); }
      announcer.textContent = (oldReport ? 'The report was replaced by a new revision.' : 'A report was submitted.');
    }
    if (added || changed) announcer.textContent = 'Case updated: ' + (added ? added + ' new' : '') + (added && changed ? ', ' : '') + (changed ? changed + ' changed' : '') + '.';
  }
  function refetch() {
    if (fetching) { again = true; return; }
    fetching = true;
    getView().then(function (got) {
      fetching = false;
      if (got.version !== version) apply(got);
      if (source && source.readyState === 1) setState('live');
      if (again) { again = false; refetch(); }
    }, function () {
      fetching = false;
      again = false;
      setState('lost');
    });
  }
  function connect() {
    if (retryTimer) { clearTimeout(retryTimer); retryTimer = null; }
    source = new EventSource('events');
    var reconnect = state !== 'live';
    source.addEventListener('open', function () {
      // After a loss, read the view again even when the version looks the same.
      if (reconnect || state !== 'live') refetch();
      reconnect = false;
    });
    source.addEventListener('changed', function (ev) {
      var d;
      try { d = JSON.parse(ev.data); } catch (e) { return; }
      if (d.version !== version) refetch(); else if (!fetching) setState('live');
    });
    source.addEventListener('error', function () {
      if (source.readyState === 2) {
        // The server refused the stream (or is gone for good): try again slowly.
        setState('closed');
        source.close();
        retryTimer = setTimeout(connect, 5000);
      } else {
        setState('lost');
      }
    });
  }
  app.setAttribute('data-version', String(version));
  if (window.EventSource) connect();
  }
})();
