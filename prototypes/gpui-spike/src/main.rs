//! gpui-spike: the case viewer as a native window on gpui-kit (bn-25w9).
//!
//! `gpui-spike [--light] [--screen <route>] [--shot <out.png>] <dump.json>`
//!
//! A throwaway spike. It reads the case-viewer prototype's dump JSON, derives
//! a few screens (src/model.rs) and shows them with gpui-kit's stock
//! components and default theme. A watcher thread polls the dump's mtime
//! every 500 ms and the window re-renders on change.

mod model;

use gpui_kit::component::{
    ActiveTheme, Disableable as _, Sizable as _, Theme, ThemeMode,
    button::{Button, ButtonVariants as _},
    h_flex,
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem},
    table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow},
    tag::Tag,
    text::TextView,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;
use model::{Model, Part};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// Links clicked inside a TextView arrive in a Send + Sync callback, which
/// cannot hold the view; they are queued here and drained on the next render.
type NavQueue = Arc<Mutex<Vec<String>>>;

const SECTIONS: [(&str, &str); 6] = [
    ("sec:summary", "Summary"),
    ("sec:answers", "Decisions / Conclusions"),
    ("sec:options", "Options / Explanations"),
    ("sec:comparisons", "Comparisons"),
    ("sec:tests", "Tests"),
    ("sec:evidence", "Evidence"),
];

struct CaseView {
    path: PathBuf,
    model: Model,
    error: Option<String>,
    stack: Vec<String>,
    scroll: HashMap<String, ScrollHandle>,
    list_scroll: UniformListScrollHandle,
    nav: NavQueue,
    reloads: usize,
    _watch: Task<()>,
}

impl CaseView {
    fn new(path: PathBuf, model: Model, start: String, cx: &mut Context<Self>) -> Self {
        // The watcher: a plain thread polls mtime every 500 ms, parses the dump
        // off the UI thread, and sends the new model over a channel. A gpui task
        // on the foreground executor receives it and swaps it into the view.
        let (tx, rx) = futures::channel::mpsc::unbounded::<Result<Model, String>>();
        let watch_path = path.clone();
        std::thread::spawn(move || {
            let mtime = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            let mut last: Option<SystemTime> = mtime(&watch_path);
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let now = mtime(&watch_path);
                if now.is_some() && now != last {
                    last = now;
                    if tx.unbounded_send(model::load(&watch_path)).is_err() {
                        return;
                    }
                }
            }
        });
        let watch = cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            let mut rx = rx;
            while let Some(result) = rx.next().await {
                let alive = this.update(cx, |view, cx| {
                    match result {
                        Ok(m) => {
                            view.model = m;
                            view.error = None;
                            view.reloads += 1;
                        }
                        Err(e) => view.error = Some(e),
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        CaseView {
            path,
            model,
            error: None,
            stack: vec![start],
            scroll: HashMap::new(),
            list_scroll: UniformListScrollHandle::new(),
            nav: Arc::new(Mutex::new(vec![])),
            reloads: 0,
            _watch: watch,
        }
    }

    fn go(&mut self, to: String) {
        if to == "row:conditions" {
            // The prototype scrolls to the Conditions row; here we only stay on the summary.
            return;
        }
        if self.stack.last() != Some(&to) {
            self.stack.push(to);
        }
    }

    fn handle(&mut self, key: &str) -> ScrollHandle {
        self.scroll.entry(key.to_string()).or_default().clone()
    }
}

// ---- small builders ----------------------------------------------------

fn tag(key: &str) -> Tag {
    let (word, tone) = model::status(key);
    let t = match tone {
        "good" => Tag::success(),
        "warn" => Tag::warning(),
        "bad" => Tag::danger(),
        "info" => Tag::info(),
        _ => Tag::secondary(),
    };
    t.small().child(word)
}

fn tone_color(key: &str, cx: &App) -> Hsla {
    let th = cx.theme();
    match model::status(key).1 {
        "good" => th.success,
        "warn" => th.warning,
        "bad" => th.danger,
        "info" => th.info,
        _ => th.muted_foreground,
    }
}

fn md_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if "\\`*_[]<>#|~!".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn sup(n: usize) -> String {
    const D: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    n.to_string()
        .chars()
        .map(|c| D[c.to_digit(10).unwrap() as usize])
        .collect()
}

/// Running text with inline links, as Markdown in a selectable TextView.
/// Link clicks go to the nav queue; link titles become tooltips.
fn para(id: impl Into<SharedString>, parts: &[Part], tail: &str, nav: &NavQueue) -> TextView {
    let mut md = String::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    for p in parts {
        match p {
            Part::T(t) => md.push_str(&md_escape(t)),
            Part::L { to, t, title } => {
                let url = format!("spike://{}", to);
                if let Some(ti) = title {
                    titles.insert(url.clone(), ti.clone());
                }
                md.push_str(&format!("[{}](<{}>)", md_escape(t), url));
            }
        }
    }
    md.push_str(tail);
    let nav = nav.clone();
    let titles = Arc::new(titles);
    let id: SharedString = id.into();
    TextView::markdown(ElementId::Name(id), md)
        .selectable(true)
        .on_link_click(move |url, _, window, _| {
            if let Some(to) = url.strip_prefix("spike://") {
                nav.lock().unwrap().push(to.to_string());
                window.refresh();
            }
        })
        .link_tooltip(move |url, window, cx| {
            let text = titles
                .get(url.as_ref())
                .cloned()
                .unwrap_or_else(|| url.trim_start_matches("spike://").to_string());
            Tooltip::new(text).build(window, cx)
        })
}

fn heading(text: &str) -> Div {
    div()
        .text_xl()
        .font_weight(FontWeight::SEMIBOLD)
        .mt_6()
        .mb_2()
        .child(text.to_string())
}

fn small_caps(text: &str, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_uppercase())
}

// ---- screens -----------------------------------------------------------

impl CaseView {
    fn summary(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.model.summary;
        let nav = &self.nav;
        let mut v = v_flex().gap_1();

        // 1. The answer.
        v = v.child(heading("The answer"));
        v = v.child(small_caps("The question", cx));
        v = v.child(
            para(
                "q",
                &[Part::L {
                    to: s.question_to.clone(),
                    t: s.question.clone(),
                    title: None,
                }],
                "",
                nav,
            )
            .text_lg(),
        );
        for (i, (id, title, badges)) in s.answers.iter().enumerate() {
            let mut card = v_flex()
                .gap_2()
                .p_4()
                .mt_2()
                .rounded_md()
                .bg(cx.theme().secondary);
            card = card.child(small_caps(&format!("Current {}", s.answer_kind), cx));
            let mut head = h_flex().gap_2().items_start();
            head = head.child(
                div().flex_1().child(
                    para(
                        format!("card-{i}"),
                        &[Part::L {
                            to: id.clone(),
                            t: title.clone(),
                            title: None,
                        }],
                        "",
                        nav,
                    )
                    .text_lg(),
                ),
            );
            for b in badges {
                head = head.child(tag(b));
            }
            card = card.child(head);
            if let Some(but) = &s.but {
                card = card.child(para(format!("but-{i}"), but, "", nav));
            }
            v = v.child(card);
        }

        // 2. How far to trust it.
        if !s.trust.is_empty() {
            v = v.child(heading("How far to trust it"));
            let mut list = v_flex().gap_2();
            for (i, r) in s.trust.iter().enumerate() {
                let mut parts = r.parts.clone();
                for (k, seg) in r.bar.iter().enumerate() {
                    if k > 0 {
                        parts.push(Part::T(" · ".into()));
                    }
                    parts.push(Part::T(format!("{} {}", seg.n, seg.word)));
                }
                parts.extend(r.after.iter().cloned());
                let tail = r.mark.map(sup).unwrap_or_default();
                let mut row = h_flex().gap_3().items_start();
                row = row.child(
                    div()
                        .w(px(128.))
                        .flex_none()
                        .pt(px(3.))
                        .child(small_caps(&r.label, cx)),
                );
                row = row.child(div().flex_1().min_w_0().child(para(
                    format!("trust-{i}"),
                    &parts,
                    &tail,
                    nav,
                )));
                if !r.bar.is_empty() {
                    let total: usize = r.bar.iter().map(|x| x.n).sum::<usize>().max(1);
                    let mut bar = h_flex()
                        .w(px(200.))
                        .flex_none()
                        .h(px(8.))
                        .mt(px(8.))
                        .rounded_sm()
                        .overflow_hidden()
                        .gap(px(1.));
                    for seg in &r.bar {
                        bar = bar.child(
                            div()
                                .h_full()
                                .w(relative(seg.n as f32 / total as f32))
                                .bg(tone_color(&seg.key, cx)),
                        );
                    }
                    row = row.child(bar);
                }
                list = list.child(row);
            }
            v = v.child(list);
            if !s.notes.is_empty() {
                let mut notes = v_flex()
                    .mt_3()
                    .gap_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground);
                notes = notes.child("Worked out by this viewer, not recorded by the product:");
                for (k, n) in s.notes.iter().enumerate() {
                    notes = notes.child(format!("{} {}", sup(k + 1), n));
                }
                v = v.child(notes);
            }
        }

        // 3. What is still open.
        v = v.child(heading("What is still open"));
        v = v.child(small_caps(
            &format!("Open items, ranked ({})", s.open.len()),
            cx,
        ));
        let mut list = v_flex()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .p_2();
        let mut divided = false;
        for (i, it) in s.open.iter().enumerate() {
            if it.tier != "next" && !divided {
                divided = true;
                list = list.child(
                    h_flex()
                        .gap_2()
                        .my_1()
                        .items_center()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(div().h(px(1.)).w(px(24.)).bg(cx.theme().border))
                        .child("Not ranked by the product")
                        .child(div().h(px(1.)).flex_1().bg(cx.theme().border)),
                );
            }
            let to = it.to.clone();
            let mut row = h_flex()
                .id(("open", i))
                .gap_2()
                .items_start()
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(|st| st.bg(cx.theme().list_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.go(to.clone());
                    cx.notify();
                }));
            row = row.child(
                div()
                    .w(px(20.))
                    .text_color(cx.theme().muted_foreground)
                    .child(it.rank.map(|r| format!("{r}.")).unwrap_or_default()),
            );
            row = row.child(tag(&it.tag));
            let mut text = v_flex().flex_1().min_w_0().child(it.heading.clone());
            if !it.links.is_empty() {
                let mut parts = vec![Part::T("Blockers: ".into())];
                parts.extend(it.links.iter().cloned());
                text = text.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(para(format!("open-links-{i}"), &parts, "", nav)),
                );
            }
            list = list.child(row.child(text));
        }
        v = v.child(list);
        if let Some(r) = &s.remark {
            v = v.child(heading("Notes on this record")).child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(r.clone()),
            );
        }
        v
    }

    fn grid(&self, cx: &mut Context<Self>) -> Div {
        let Some(gr) = &self.model.grid else {
            return v_flex()
                .child(heading("Comparisons"))
                .child("This case has no comparisons.");
        };
        let mut head =
            TableRow::new().child(TableHead::new().w(px(200.)).flex_none().child("Option"));
        for (j, c) in gr.cols.iter().enumerate() {
            let full = c.full.clone();
            let mut cell = v_flex()
                .id(("col", j))
                .whitespace_normal()
                .child(c.name.clone())
                .tooltip(move |w, cx| Tooltip::new(full.clone()).build(w, cx));
            if c.flag {
                cell = cell.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("hard"),
                );
            }
            head = head.child(TableHead::new().flex_1().h_auto().py_1().child(cell));
        }
        let mut body = TableBody::new();
        for (i, r) in gr.rows.iter().enumerate() {
            let full = r.full.clone();
            let to = r.to.clone();
            let mut name = v_flex()
                .id(("row", i))
                .items_start()
                .gap_1()
                .cursor_pointer()
                .child(r.name.clone())
                .tooltip(move |w, cx| Tooltip::new(full.clone()).build(w, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.go(to.clone());
                    cx.notify();
                }));
            if r.flag {
                name = name.child(tag("chosen"));
            }
            let mut row = TableRow::new().child(
                TableCell::new()
                    .w(px(200.))
                    .flex_none()
                    .h_auto()
                    .py_1()
                    .child(name),
            );
            for (j, c) in gr.cells[i].iter().enumerate() {
                let cell = match c {
                    None => div()
                        .text_color(cx.theme().muted_foreground)
                        .child("—")
                        .into_any_element(),
                    Some(c) => {
                        let to = c.to.clone();
                        let why = c.why.clone();
                        let (word, _) = model::status(&c.outcome);
                        let mut el = h_flex()
                            .id(("cell", i * 100 + j))
                            .gap_1()
                            .cursor_pointer()
                            .child(
                                div()
                                    .size(px(8.))
                                    .rounded_full()
                                    .bg(tone_color(&c.outcome, cx)),
                            )
                            .child(word)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.go(to.clone());
                                cx.notify();
                            }));
                        if c.uncertain {
                            el = el.opacity(0.75).child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().warning)
                                    .child("?"),
                            );
                            if let Some(why) = why {
                                el =
                                    el.tooltip(move |w, cx| Tooltip::new(why.clone()).build(w, cx));
                            }
                        }
                        el.into_any_element()
                    }
                };
                row = row.child(TableCell::new().flex_1().child(cell));
            }
            body = body.child(row);
        }
        v_flex()
            .child(heading("How the options compared"))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).mb_2().child(format!(
                "Options (chosen first) against criteria (hard first). {} uncertain cells are marked “?”. Short labels are shortened by this viewer; hover for the full title.",
                gr.uncertain
            )))
            .child(Table::new().accessibility_label("Options by criteria").child(TableHeader::new().child(head)).child(body))
    }

    fn tests(&self, cx: &mut Context<Self>) -> Div {
        let mut v = v_flex().child(heading("Tests"));
        for (g, rows) in &self.model.tests {
            v = v.child(small_caps(&format!("{g} ({})", rows.len()), cx).mt_3());
            for (i, r) in rows.iter().enumerate() {
                let to = r.to.clone();
                v = v.child(
                    h_flex()
                        .id(SharedString::from(format!("t-{g}-{i}")))
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(|st| st.bg(cx.theme().list_hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.go(to.clone());
                            cx.notify();
                        }))
                        .child(tag(&r.badge))
                        .child(r.title.clone()),
                );
            }
        }
        v
    }

    /// Evidence as a virtual list (uniform_list renders only the visible rows).
    fn evidence(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.model.evidence.clone();
        let n = rows.len();
        let view = cx.entity().downgrade();
        v_flex()
            .size_full()
            .child(
                heading("Evidence").child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{n} observations, newest first (virtual list)")),
                ),
            )
            .child(
                uniform_list("evidence", n, move |range, _, cx| {
                    range
                        .map(|i| {
                            let r = &rows[i];
                            let to = r.to.clone();
                            let view = view.clone();
                            h_flex()
                                .id(("ev", i))
                                .gap_2()
                                .px_2()
                                .h(px(32.))
                                .items_center()
                                .cursor_pointer()
                                .hover(|st| st.bg(cx.theme().list_hover))
                                .on_click(move |_, _, cx| {
                                    let _ = view.update(cx, |this, cx| {
                                        this.go(to.clone());
                                        cx.notify();
                                    });
                                })
                                .child(tag(&r.badge))
                                .child(div().truncate().child(r.title.clone()))
                        })
                        .collect()
                })
                .track_scroll(&self.list_scroll)
                .flex_1(),
            )
            .into_any_element()
    }

    fn list_of(&self, title: &str, kinds: &[&str], cx: &mut Context<Self>) -> Div {
        let mut v = v_flex().child(heading(title));
        let mut ids: Vec<(&String, &model::Record)> = self
            .model
            .records
            .iter()
            .filter(|(k, _)| kinds.iter().any(|p| k.starts_with(&format!("{p}_"))))
            .collect();
        ids.sort_by(|a, b| a.0.cmp(b.0));
        for (i, (id, r)) in ids.into_iter().enumerate() {
            let to = id.clone();
            let mut row = h_flex()
                .id(SharedString::from(format!("l-{i}")))
                .gap_2()
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(|st| st.bg(cx.theme().list_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.go(to.clone());
                    cx.notify();
                }));
            for b in r.badges.iter().take(1) {
                row = row.child(tag(b));
            }
            v = v.child(row.child(div().flex_1().child(format!("{}: {}", r.kind, r.title))));
        }
        v
    }

    fn record(&self, id: &str, cx: &mut Context<Self>) -> Div {
        let Some(r) = self.model.records.get(id) else {
            return v_flex().child(heading("Not found")).child(id.to_string());
        };
        let mut v = v_flex().gap_2();
        v = v.child(small_caps(&r.kind, cx).mt_4());
        v = v.child(
            para(
                SharedString::from(format!("rec-title-{id}")),
                &[Part::T(r.title.clone())],
                "",
                &self.nav,
            )
            .text_xl(),
        );
        let mut badges = h_flex().gap_2();
        for b in &r.badges {
            badges = badges.child(tag(b));
        }
        v = v.child(badges);
        for (i, (label, parts)) in r.fields.iter().enumerate() {
            v = v.child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .mt_1()
                    .child(
                        div()
                            .w(px(160.))
                            .flex_none()
                            .pt(px(3.))
                            .child(small_caps(label, cx)),
                    )
                    .child(div().flex_1().min_w_0().child(para(
                        SharedString::from(format!("rec-{id}-{i}")),
                        parts,
                        "",
                        &self.nav,
                    ))),
            );
        }
        v
    }
}

impl Render for CaseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let queued: Vec<String> = std::mem::take(&mut *self.nav.lock().unwrap());
        for to in queued {
            self.go(to);
        }
        let route = self
            .stack
            .last()
            .cloned()
            .unwrap_or_else(|| "sec:summary".into());
        let section = if route.starts_with("sec:") {
            route.clone()
        } else {
            String::new()
        };

        let mut menu = SidebarMenu::new();
        for (key, label) in SECTIONS {
            let label = match (key, self.model.evaluative) {
                ("sec:answers", true) => "Decisions",
                ("sec:answers", false) => "Conclusions",
                ("sec:options", true) => "Options",
                ("sec:options", false) => "Explanations",
                _ => label,
            };
            let k = key.to_string();
            menu = menu.child(SidebarMenuItem::new(label).active(section == key).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.go(k.clone());
                    cx.notify();
                }),
            ));
        }
        let sidebar = Sidebar::new("nav")
            .header(
                v_flex()
                    .p_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Case viewer"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.model.case_title.clone()),
                    ),
            )
            .child(SidebarGroup::new("Sections").child(menu));

        let back = Button::new("back")
            .ghost()
            .label("← Back")
            .disabled(self.stack.len() < 2)
            .on_click(cx.listener(|this, _, _, cx| {
                if this.stack.len() > 1 {
                    this.stack.pop();
                }
                cx.notify();
            }));
        let status = format!(
            "{} · journal step {} · reloaded {}×{}",
            self.path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default(),
            self.model.sequence,
            self.reloads,
            self.error
                .as_ref()
                .map(|e| format!(" · reload failed: {e}"))
                .unwrap_or_default()
        );
        let top = h_flex()
            .gap_3()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .items_center()
            .child(back)
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(status),
            );

        let content: AnyElement = match route.as_str() {
            "sec:summary" => self.summary(cx).into_any_element(),
            "sec:comparisons" => self.grid(cx).into_any_element(),
            "sec:tests" => self.tests(cx).into_any_element(),
            "sec:evidence" => self.evidence(cx),
            "sec:answers" => self
                .list_of(
                    if self.model.evaluative {
                        "Decisions"
                    } else {
                        "Conclusions"
                    },
                    &["dec", "concl"],
                    cx,
                )
                .into_any_element(),
            "sec:options" => self
                .list_of(
                    if self.model.evaluative {
                        "Options"
                    } else {
                        "Explanations"
                    },
                    &["opt", "hyp", "asm"],
                    cx,
                )
                .into_any_element(),
            "sec:reviews" => self.list_of("Reviews", &["rev"], cx).into_any_element(),
            other => self.record(other, cx).into_any_element(),
        };
        let main = if route == "sec:evidence" {
            div().flex_1().min_h_0().px_6().pb_4().child(content)
        } else {
            let handle = self.handle(&route);
            div().flex_1().min_h_0().child(
                div()
                    .id(SharedString::from(format!("scroll-{route}")))
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&handle)
                    .child(div().max_w(px(1000.)).px_6().pb_8().child(content)),
            )
        };

        h_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(sidebar)
            .child(v_flex().flex_1().h_full().min_w_0().child(top).child(main))
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut light, mut path, mut screen, mut shot, mut steps) = (
        false,
        None,
        "sec:summary".to_string(),
        None::<PathBuf>,
        Vec::<String>::new(),
    );
    while let Some(a) = args.next() {
        match a.as_str() {
            "--light" => light = true,
            "--screen" => screen = args.next().expect("--screen <route>"),
            "--shot" => shot = Some(args.next().expect("--shot <out.png>").into()),
            "--do" => steps.push(args.next().expect("--do <step>")),
            _ => path = Some(PathBuf::from(a)),
        }
    }
    let path =
        path.expect("usage: gpui-spike [--light] [--screen <route>] [--shot out.png] <dump.json>");
    let t0 = std::time::Instant::now();
    let model = model::load(&path).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("model built in {:?}", t0.elapsed());
    if let Some(out) = shot {
        headless::shot(path, model, screen, light, out, steps);
        return;
    }
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        // The one-line theme switch.
        Theme::change(
            if light {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            None,
            cx,
        );
        let bounds = Bounds::centered(None, size(px(1280.), px(900.)), cx);
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Case viewer (gpui spike)".into()),
                    ..Default::default()
                }),
                app_id: Some("gpui-spike".into()),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|cx| CaseView::new(path, model, screen, cx)),
        )
        .expect("failed to open window");
    });
}

#[cfg(feature = "headless")]
mod headless {
    use super::*;
    use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
    /// Renders one screen offscreen (GPUI's headless WGPU renderer) and saves a PNG.
    /// Steps (logical px): click:x,y  hover:x,y  drag:x1,y1,x2,y2  key:ctrl-c  wait:ms  clip
    pub fn shot(
        path: PathBuf,
        model: Model,
        screen: String,
        light: bool,
        out: PathBuf,
        steps: Vec<String>,
    ) {
        let dump = path.clone();
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(gpui_kit::assets::Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(gpui_kit::init);
        cx.update(|cx| {
            Theme::change(
                if light {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                },
                None,
                cx,
            )
        });
        let (handle, _) = cx
            .update(|cx| {
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds {
                            origin: Default::default(),
                            size: size(px(1280.), px(900.)),
                        })),
                        focus: false,
                        show: false,
                        ..Default::default()
                    },
                    cx,
                    |_, cx| cx.new(|cx| CaseView::new(path, model, screen, cx)),
                )
            })
            .expect("open offscreen window");
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
        for step in steps {
            let (op, arg) = step.split_once(':').unwrap_or((step.as_str(), ""));
            let n: Vec<f32> = arg.split(',').filter_map(|x| x.parse().ok()).collect();
            let p = |i: usize| point(px(n[i]), px(n[i + 1]));
            match op {
                "click" => cx
                    .update_window(handle, |_, w, cx| {
                        w.pointer_move(p(0), None, cx);
                        w.pointer_down(p(0), MouseButton::Left, cx);
                        w.pointer_up(p(0), MouseButton::Left, cx);
                    })
                    .unwrap(),
                "hover" => cx
                    .update_window(handle, |_, w, cx| w.pointer_move(p(0), None, cx))
                    .unwrap(),
                "drag" => cx
                    .update_window(handle, |_, w, cx| {
                        w.pointer_move(p(0), None, cx);
                        w.pointer_down(p(0), MouseButton::Left, cx);
                        w.pointer_move(p(2), Some(MouseButton::Left), cx);
                        w.pointer_up(p(2), MouseButton::Left, cx);
                    })
                    .unwrap(),
                "key" => cx
                    .update_window(handle, |_, w, cx| w.press(arg, cx))
                    .unwrap(),
                "wait" => {
                    cx.advance_clock(Duration::from_millis(n[0] as u64));
                    cx.run_until_parked();
                }
                "clip" => {
                    let text = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
                    eprintln!("clipboard: {text:?}");
                }
                "wheel" => cx
                    .update_window(handle, |_, w, cx| {
                        w.dispatch_event(
                            PlatformInput::Scroll(ScrollEvent {
                                position: p(0),
                                delta: ScrollDelta::Pixels(point(px(0.), px(n[2]))),
                                ..Default::default()
                            }),
                            cx,
                        );
                    })
                    .unwrap(),
                // Rewrite the dump (same bytes, new mtime), then wait in real time for the watcher.
                "touch" => {
                    let bytes = std::fs::read(&dump).unwrap();
                    std::fs::write(&dump, bytes).unwrap();
                    std::thread::sleep(Duration::from_millis(1500));
                }
                // What the accessibility tree exposes (AccessKit nodes the kit registered).
                "a11y" => cx
                    .update_window(handle, |_, w, _| {
                        use gpui_kit::test::TestQueryExt as _;
                        for e in w.elements() {
                            eprintln!("a11y: {e:?}");
                        }
                    })
                    .unwrap(),
                other => panic!("unknown step {other}"),
            }
            cx.run_until_parked();
            cx.update_window(handle, |_, window, cx| window.render_frame(cx))
                .unwrap();
        }
        let img = cx
            .capture_screenshot(handle)
            .expect("offscreen rendering must be available");
        img.save(&out).expect("save png");
        eprintln!("wrote {}", out.display());
    }
}

#[cfg(not(feature = "headless"))]
mod headless {
    use super::*;
    pub fn shot(_: PathBuf, _: Model, _: String, _: bool, _: PathBuf, _: Vec<String>) {
        eprintln!(
            "--shot needs the `headless` feature: cargo run --features headless -- --shot out.png <dump.json>"
        );
        std::process::exit(2);
    }
}
