//! A report's status (bn-3hne): "Final." with how the case closed, or the
//! draft banner of ADR 0028 item 8 (bn-hs4l), with the steps that stand
//! between the report and a final one and the next step.
//!
//! The report kinds word it once, from the finishing steps on the pinned
//! snapshot, and write it as Markdown under the title. `export` and
//! `report` print the same words as plain lines from
//! [`super::ExportPlan::status`], so no caller reads them back out of the
//! rendered file.

use std::cell::RefCell;

use serde::Serialize;

/// Whether the case is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    /// The case is closed, with whatever outcome.
    Final,
    /// The case is not closed: what the report says may change.
    Draft,
}

/// The status a report opens with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReportStatus {
    pub state: ReportState,
    /// The words in bold: "Final.", "Draft." or "Draft: no accepted
    /// choice.".
    pub lead: String,
    /// The rest of the first line, such as "Closed as answered on DAY." or
    /// "4 steps stand between this and a final answer:".
    pub rest: String,
    /// One line per kind of finishing step, in the order of the work,
    /// without its number.
    pub steps: Vec<String>,
    /// "Next step: …", when the status names one.
    pub next_step: Option<String>,
}

impl ReportStatus {
    /// The first line, plain: "Draft. 4 steps stand between this and a
    /// final answer:".
    pub fn head(&self) -> String {
        format!("{} {}", self.lead, self.rest)
    }

    /// The status as plain lines: the head, the numbered steps and the
    /// next step.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.head()];
        lines.extend(
            self.steps
                .iter()
                .enumerate()
                .map(|(index, step)| format!("{}. {step}", index + 1)),
        );
        lines.extend(self.next_step.clone());
        lines
    }

    /// The status as the report writes it, ending with a newline.
    pub(crate) fn markdown(&self) -> String {
        let mut out = format!("**{}** {}\n", self.lead, self.rest);
        for (index, step) in self.steps.iter().enumerate() {
            out.push_str(&format!("{}. {step}\n", index + 1));
        }
        if let Some(next) = &self.next_step {
            out.push_str(&format!("\n{next}\n"));
        }
        out
    }

    /// Every line rewritten by `rewrite`, as a remapped export rewrites the
    /// record IDs of its files.
    pub(crate) fn try_map<E>(
        self,
        mut rewrite: impl FnMut(&str) -> Result<String, E>,
    ) -> Result<Self, E> {
        Ok(Self {
            state: self.state,
            lead: rewrite(&self.lead)?,
            rest: rewrite(&self.rest)?,
            steps: self
                .steps
                .iter()
                .map(|step| rewrite(step))
                .collect::<Result<_, E>>()?,
            next_step: self.next_step.as_deref().map(&mut rewrite).transpose()?,
        })
    }
}

/// Where a report kind leaves its status while it plans its files.
#[derive(Debug, Default)]
pub struct StatusSlot(RefCell<Option<ReportStatus>>);

impl StatusSlot {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn set(&self, status: ReportStatus) {
        *self.0.borrow_mut() = Some(status);
    }

    pub(crate) fn take(&self) -> Option<ReportStatus> {
        self.0.borrow_mut().take()
    }
}
