//! Report notes (bn-3jki): the report the agent wrote and `report submit`
//! recorded, in plain words, with the records it cites, the check's
//! warnings and the exact text as an inert block. Reviews and objections of
//! the report follow, as for any reviewable record.

use std::fmt::Write as _;

use investigation_core::report_ops;

use super::Facts;
use crate::{
    RenderError,
    evidence::{MAX_LISTED, prose},
    note::text_at,
    text::{fenced_block, inline_code},
};

pub(super) fn sections(f: &mut Facts<'_, '_, '_>) -> Result<(), RenderError> {
    let body = &f.record.body;
    let _ = writeln!(f.out, "- {}", report_ops::plain_summary(body));
    if f.notes.shows_positions()
        && let Some(snapshot) = body["snapshot"].as_u64()
    {
        let _ = writeln!(f.out, "- Checked at: snapshot {snapshot}");
    }
    f.word("Bytes", "bytes");
    f.text_present("Why this revision", "change_reason");
    // bn-3nbw: why a Draft leaves steps its submitter could take.
    let left: Vec<_> = body["draft_reasons"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    if !left.is_empty() {
        let _ = writeln!(f.out, "- Steps left with a reason:");
        for given in left.iter().take(MAX_LISTED) {
            let _ = writeln!(
                f.out,
                "  - {}: {}",
                inline_code(text_at(given, "step").unwrap_or_default()),
                prose(text_at(given, "reason").unwrap_or_default())
            );
        }
        if left.len() > MAX_LISTED {
            let _ = writeln!(f.out, "  - and {} more", left.len() - MAX_LISTED);
        }
    }
    f.references("Cites", "cited_refs", "no record")?;
    let warnings: Vec<_> = body["warnings"].as_array().into_iter().flatten().collect();
    if !warnings.is_empty() {
        let _ = writeln!(f.out, "- Warnings of the check:");
        for warning in warnings.iter().take(MAX_LISTED) {
            let text = prose(text_at(warning, "warning").unwrap_or_default());
            match warning["line"].as_u64() {
                Some(line) => {
                    let _ = writeln!(f.out, "  - line {line}: {text}");
                }
                None => {
                    let _ = writeln!(f.out, "  - {text}");
                }
            }
        }
        if warnings.len() > MAX_LISTED {
            let _ = writeln!(f.out, "  - and {} more", warnings.len() - MAX_LISTED);
        }
    }
    f.heading("Text");
    let _ = writeln!(
        f.out,
        "The report as submitted, byte for byte; its digest is {}.\n",
        inline_code(text_at(body, "digest").unwrap_or("not recorded"))
    );
    f.out
        .push_str(&fenced_block(text_at(body, "text").unwrap_or_default(), ""));
    Ok(())
}
