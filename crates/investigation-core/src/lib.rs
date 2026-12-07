//! Domain records, lifecycle validation and versioned contracts.

/// The name used by the standalone command.
pub const PROGRAM_NAME: &str = "investigation";

pub mod absence_gate;
pub mod advice_feedback;
pub mod answer_hedge;
pub mod attempt;
pub mod authored_text;
pub mod basis;
pub mod blindspot;
pub mod blindspot_review;
pub mod brief_select;
pub mod case;
mod case_ops;
pub mod catalog;
pub mod classification;
mod classification_ops;
pub mod command;
pub mod confidence;
pub mod coverage;
mod coverage_ops;
pub mod decision_ops;
pub mod derivation;
#[doc(hidden)]
pub mod derived_check;
pub mod evaluate;
pub mod evaluate_ops;
pub mod evidence;
pub mod evidence_reuse;
pub mod explain;
mod explain_ops;
pub mod external_ref;
pub mod final_status;
pub mod finishing;
pub mod freshness;
pub mod gap_explain;
pub mod gap_page;
pub mod gap_rules;
pub mod guardrails;
pub mod guidance;
pub mod header;
pub mod human_file;
pub mod identity;
pub mod inherited_trust;
pub mod input;
pub mod known_fields;
pub mod lessons;
pub mod lessons_ops;
pub mod likelihood;
pub mod local_path;
pub mod measurement_fields;
pub mod measurement_flags;
pub mod measurement_ops;
pub mod method_pack;
pub mod method_pack_ops;
pub mod next_rank;
pub mod objection_policy;
pub mod observation_ops;
pub mod observation_revision;
pub mod origin_ops;
pub mod pack_extensions;
pub mod pack_policy;
mod parallel;
pub mod producer_run;
pub mod prose;
pub mod receipt_check;
pub mod replay_seams;
pub mod report_ops;
pub mod retention_ops;
pub mod retrospective;
pub mod retrospective_digest;
mod retrospective_ops;
pub mod review;
pub mod review_independence;
pub mod review_ops;
pub mod review_packet;
pub mod review_supersession;
pub mod schema_hint;
pub mod search_coverage;
pub mod search_text;
pub mod selector_attest;
pub mod source_ops;
pub mod source_origins;
pub mod stall;
pub mod state;
pub mod synopsis;
pub mod thread;
pub mod unequal_discount;
pub mod weighting;
pub mod wire;

#[cfg(test)]
mod tests {
    #[test]
    fn program_name_matches_the_public_command() {
        assert_eq!(super::PROGRAM_NAME, "investigation");
    }
}
