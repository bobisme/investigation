//! The teaching tail of every command's help: examples and the next command.
//!
//! Every command's `--help` ends with `Example:` or `Examples:` lines that
//! parse against the live tree and one `Next:` line naming the command an
//! agent runs after it. The commands keep their own explanatory text; this
//! table adds only what is missing, so the label and the shape stay the same
//! everywhere. `help_lint` fails when a command lacks either one, when a line
//! does not parse, or when an example needs an environment variable or `cd`.
//!
//! Examples use `--workspace ./casework`, never the working directory, and
//! `<NAME>` placeholders for IDs the previous command printed.

use clap::Command;

/// Help text added to one command: examples (only when the command has none)
/// and the next command (only when the command names none).
struct Teach {
    path: &'static [&'static str],
    examples: &'static [&'static str],
    next: &'static str,
    /// A paragraph before the examples, or empty.
    note: &'static str,
}

macro_rules! t {
    ($path:expr, [$($example:expr),* $(,)?], $next:expr) => {
        Teach { path: $path, examples: &[$($example),*], next: $next, note: "" }
    };
    ($path:expr, [$($example:expr),* $(,)?], $next:expr, $note:expr) => {
        Teach { path: $path, examples: &[$($example),*], next: $next, note: $note }
    };
}

/// The finishing path in one phrase (ADR 0035): every help line, receipt and
/// quick-reference entry that says how to finish uses it, so they read alike.
macro_rules! finish_path {
    () => {
        "run report draft, write its slots, run report check, then report submit"
    };
}
pub(crate) use finish_path;

/// The paragraph that ends the help of every common write.
macro_rules! writes_tail {
    () => {
        concat!(
            "\
Several writes in one call: put one command per line in a file and run batch
FILE. o1: at the start of a line labels its item, and @o1 names it in later
lines and later batches of the case. A write needs no brief after it; brief is
for a handoff or a review. To finish, follow next until the case closes, or say
what is left, then:
",
            finish_path!(),
            "."
        )
    };
}

/// The cost advice of every common write (bn-3dri: with one command per
/// operation and a brief after each, haiku investigators made 21 CLI calls a
/// run and 17 of 96 ran out of output).
const WRITES: &str = writes_tail!();

/// What `conclusion supersede` does, in its help (bn-3o68).
const SUPERSEDE: &str = concat!(
    "\
The earlier conclusion becomes superseded, names its successor and keeps its
history; the report lists it under Earlier answers. The successor must be a
different active conclusion: record it first, or label it in the same batch:
  c2: conclusion add 'Both factors slowed the warm path' --support <OBS_ID>
  conclusion supersede <CONCL_ID> --by @c2 --reason 'It names both factors'

",
    writes_tail!()
);

/// What `conclusion retract` does, in its help (bn-3o68).
const RETRACT: &str = concat!(
    "\
The conclusion becomes retracted: it no longer counts as an answer and keeps its
history; the report lists it under Earlier answers. To replace an answer with a
better one, record the new one and use conclusion supersede instead.

",
    writes_tail!()
);

/// What each `--relation` means, in the assessment help.
const RELATIONS: &str = concat!(
    "\
Relations: supports, contradicts (evidence against the subject), non_diagnostic
(bears on neither side), inconclusive (cannot tell). Only a valid observation can
support or contradict; one quoted by --lines or --quote is valid unless you say otherwise.

When nothing was found, --evidence names what you tried. Add --looked-for,
--not-covered, and --control: a result where the same test did show what you
looked for, such as a known fault or a known slow run. If none was possible, say
why with --no-control. Then record conclusion add ... --claim-form absence on this
assessment, one claim per area. The tool cannot judge whether you tested enough.

",
    writes_tail!()
);

/// What a conclusion names besides its support (bn-1amh, ADR 0029).
const CONCLUSION: &str = concat!(
    "\
Name what the answer means: --confirms HYP for the explanation it affirms (the
reasons of the assessments that support it become the answer's reasoning),
--rules-out HYP for each rival the evidence rejects (what contradicts it is shown
as why), --keeps-open HYP --open-reason TEXT for a rival it leaves open on
purpose, and --would-change TEXT for what would change the answer (the confirmed
explanation's falsifiers are added). A live rival of the same question that you
leave out is named in a warning. --contradiction is for records against the claim
that it leaves standing. show CONCL_ID prints them all in plain words.

The hypothesis you confirm links this finding to its question. Use hypothesis
add TEXT --question Q_ID to choose the right question in a larger case. If a
finding settles a question directly, use question resolve Q_ID --answer TEXT
--evidence CONCL_ID. Leave inconclusive questions open.

A claim that nothing was found takes --claim-form absence and rests on an
assessment made with --looked-for (assessment add --help). Record one per area.
When only part of a claim says so (\"no other cause was found\"), the receipt
quotes that part and asks what was tried. That warning never stops the write. A
caveat that starts \"Tried:\" or \"Not tried:\" settles it.

",
    writes_tail!()
);

/// What a review checks, both ways (bn-2pad), in the review and objection
/// help: over-claiming and under-claiming are both grounds to object.
macro_rules! review_grounds {
    () => {
        "\
Check the answer against its cited evidence both ways. Object when it claims
more than that evidence supports, or less: a hedge such as \"not confirmed\" or
\"remains open\" with nothing recorded against the answer under-claims, and the
objection names the firmer statement the evidence supports. A limit that does
not argue against the answer is a caveat, not a reason to weaken it.

"
    };
}

/// What an objection is (bn-2r83, ADR 0030 addendum), in the review and
/// objection help: one that names nothing obtainable can never be settled.
const REVIEWING: &str = concat!(
    review_grounds!(),
    "\
An objection names evidence or a check that could still be obtained and would
change the answer: objection raise --would-settle TEXT says which. A limit that
nothing available could settle is not an objection but a caveat on the answer:
conclusion amend --caveat TEXT, or the review's --caveat. Hold all the evidence
to the same standard, whether it was found early or late.

An objecting review answers, for each objection you raised since your last
review of the subject, whether what would settle it can be obtained in this
case: --obtainable OBJ_ID=yes keeps it an objection; --obtainable OBJ_ID=no
records it as a caveat of the review instead. A dry run first (--dry-run) lists
each source the answer rests on beside the others, as brief does.

",
    writes_tail!()
);

/// How an objection is answered (bn-2zzv, ADR 0030).
const OBJECTIONS: &str = concat!(
    review_grounds!(),
    "\
An objection names evidence or a check that could still be obtained and would
change the answer: objection raise --would-settle TEXT says which. A limit that
nothing available could settle is not an objection but a caveat on the answer:
conclusion amend --caveat TEXT, or the review's --caveat. Hold all the evidence
to the same standard, whether it was found early or late.

A supporting review that answers an objection resolves it: review submit
--verdict supports --answers OBJ_ID records the review and resolves the
objection in one write, and that review stays current for conclusion validate.
--resolution TEXT gives the reason; the default names the review's method. To settle
an objection otherwise, objection resolve cites the review or evidence that
answers it, and objection withdraw drops it with a reason. Only the actor who
raised an objection can withdraw it or resolve it on evidence; another actor
resolves it only with --review, citing a supporting review that answers it,
recorded by someone else. The answer's author amends the answer for it and
records a review that answers it, as next lists.

",
    writes_tail!()
);

/// How `question resolve` picks its question and fills its fields (bn-2mp3).
const QUESTION_RESOLVE: &str = concat!(
    "\
Without Q_ID it resolves the case's only open question; with several open, name
one (question list shows them). --answer alone answers it, and the reason is the
answer unless --reason gives another; an answer cites the conclusion, decision or
observation it rests on with --evidence. inconclusive, deferred and superseded
need --reason. An answered case closes with case close --outcome answered.

",
    writes_tail!()
);

/// The root help's next command, short and full (bn-2138).
pub(crate) const ROOT_NEXT: &str = "investigation start 'QUESTION' --attach ./FILE";

#[rustfmt::skip]
const TEACH: &[Teach] = &[
    t!(&[], [], ROOT_NEXT),
    t!(&["init"], [], "investigation --workspace ./casework start 'Why did the deploy fail?' --attach ./deploy.log"),
    t!(&["record"], [], "investigation --workspace ./casework receipt KEY"),
    t!(&["batch"], [], "investigation --workspace ./casework brief"),
    t!(&["start"], [], "investigation --workspace ./casework batch - <<'EOF'"),
    t!(&["source", "ingest"], ["investigation --workspace ./casework source ingest --input manifest.json", "investigation --workspace ./casework source ingest --input ./runs/producer-bundle.json"], "investigation --workspace ./casework source list"),
    t!(&["source", "read"], ["investigation --workspace ./casework source read <SOURCE_ID> --whole", "investigation --workspace ./casework source read <SOURCE_ID> --lines 1:200"], "investigation --workspace ./casework observation add 'The log reports 28 seconds' --source <SOURCE_ID> --lines 7 --caveat 'One run of the log'"),
    t!(&["source", "add"], ["investigation --workspace ./casework source add ./results.log", "investigation --workspace ./casework source add ./api.log ./db.log"], "investigation --workspace ./casework observation add 'The log reports 28 seconds' --source <SOURCE_ID> --lines 7"),
    t!(&["source", "withdraw"], ["investigation --workspace ./casework source withdraw <SOURCE_ID> --category superseded --reason 'A corrected export replaced it'"], "investigation --workspace ./casework brief"),
    t!(&["capture"], ["investigation --workspace ./casework capture begin --input begin.json"], "investigation --workspace ./casework capture begin --input begin.json"),
    t!(&["capture", "begin"], [], "investigation --workspace ./casework capture append --input append.json"),
    t!(&["capture", "append"], [], "investigation --workspace ./casework capture finalize --input finalize.json"),
    t!(&["capture", "attach"], [], "investigation --workspace ./casework capture finalize --input finalize.json"),
    t!(&["capture", "finalize"], [], "investigation --workspace ./casework brief"),
    t!(&["capture", "recover"], [], "investigation --workspace ./casework capture finalize --input finalize.json"),
    t!(&["schema"], [], "investigation --workspace ./casework batch writes.txt"),
    t!(&["onboard"], ["investigation --workspace ./casework onboard"], "investigation --workspace ./casework next"),
    t!(&["docs"], [], "investigation onboard"),
    t!(&["next"], [], "investigation --workspace ./casework show <ID>"),
    t!(&["gaps"], ["investigation --workspace ./casework gaps list", "investigation --workspace ./casework gaps audit"], "investigation --workspace ./casework next"),
    t!(&["gaps", "list"], [], "investigation --workspace ./casework next"),
    t!(&["gaps", "audit"], [], "investigation method show blindspot"),
    t!(&["method"], ["investigation method list", "investigation method show stalled"], "investigation method show NAME"),
    t!(&["method", "list"], [], "investigation method show NAME"),
    t!(&["method", "show"], [], "investigation schema --list"),
    t!(&["receipt"], [], "investigation --workspace ./casework brief"),
    t!(&["show"], ["investigation --workspace ./casework show <ID>"], "investigation --workspace ./casework explain <ID>"),
    t!(&["brief"], [], "investigation --workspace ./casework next"),
    t!(&["explain"], [], "investigation --workspace ./casework next"),
    t!(&["report", "draft"], ["investigation --workspace ./casework report draft > report.md", "investigation --workspace ./casework report draft --audience public > report.md"], "investigation --workspace ./casework report check report.md"),
    t!(&["report", "evidence"], ["investigation --workspace ./casework report evidence concl-000000000001"], "investigation --workspace ./casework report check report.md"),
    t!(&["report", "check"], ["investigation --workspace ./casework report check report.md", "investigation --workspace ./casework report check report.md --audience public"], "investigation --workspace ./casework report submit report.md"),
    t!(&["report", "submit"], [], "investigation --workspace ./casework report request-review <RPT_ID>"),
    t!(&["report", "request-review"], [], "investigation --workspace ./casework review submit <RPT_ID> --verdict supports --method 'Read each sentence against the records it cites' --isolation fresh_context_unblinded"),
    t!(&["report", "list"], ["investigation --workspace ./casework report list"], "investigation --workspace ./casework show <RPT_ID>"),
    t!(&["review"], ["investigation --workspace ./casework review packet <CONCL_ID>", "investigation --workspace ./casework review retrospective --draft"], "investigation --workspace ./casework brief"),
    t!(&["review", "packet"], [], "investigation --workspace ./casework record --input review.json"),
    t!(&["review", "retrospective"], [], "investigation --workspace ./casework next"),
    t!(&["retrospective"], ["investigation --workspace ./casework retrospective draft"], "investigation --workspace ./casework retrospective record --method 'Log tracing' --worked 'Traced the failing request' --none-misled 'Every step held' --costs 'One hour' --lesson 'Trace before patching'"),
    t!(&["retrospective", "draft"], [], "investigation --workspace ./casework retrospective record --method 'Log tracing' --worked 'Traced the failing request' --none-misled 'Every step held' --costs 'One hour' --lesson 'Trace before patching'"),
    t!(&["retrospective", "record"], ["investigation --workspace ./casework retrospective record --method 'Log tracing' --worked 'Traced the failing request' --misled 'Patched the wrong host first' --costs 'One hour' --lesson 'Trace before patching' --applies-when 'A request fails on one host' --transfer-limits 'One service'", "investigation --workspace ./casework retrospective record --method 'Log tracing' --none-misled 'Every step held' --costs 'One hour' --no-lesson-reason 'Nothing here transfers'"], "investigation --workspace ./casework case close --outcome answered --reason 'The trace settled it' --retrospective-ref <RETRO_ID>", WRITES),
    t!(&["review", "calibration"], [], "investigation --workspace ./casework brief"),
    t!(&["review", "queue"], [], "investigation --workspace ./casework brief"),
    t!(&["comparison"], ["investigation --workspace ./casework comparison revise <CMP_ID> --reason 'The poller now self-heals' --outcome meets --rationale 'Weekly tending only'"], "investigation --workspace ./casework decision propose <OPT_ID> --consequence 'Use the poller' --reopen-trigger 'Tending grows'"),
    t!(&["comparison", "revise"], ["investigation --workspace ./casework comparison revise <CMP_ID> --reason 'The poller now self-heals' --outcome meets --rationale 'Weekly tending only'", "investigation --workspace ./casework comparison revise <CMP_ID> --reason 'A second log' --evidence <OBS_ID> --evidence <OBS_ID>"], "investigation --workspace ./casework decision propose <OPT_ID> --consequence 'Use the poller' --reopen-trigger 'Tending grows' --comparison <CMP_ID>", WRITES),
    t!(&["objection"], ["investigation --workspace ./casework objection raise <CONCL_ID> 'The log covers one region only' --scope 'Region coverage' --severity material --would-settle 'The same error in a log from a second region'", "investigation --workspace ./casework objection list"], "investigation --workspace ./casework review submit <CONCL_ID> --verdict supports --method 'Checked region coverage' --isolation fresh_context_unblinded --answers <OBJ_ID>", OBJECTIONS),
    t!(&["objection", "raise"], ["investigation --workspace ./casework objection raise <CONCL_ID> 'The log covers one region only' --scope 'Region coverage' --severity material --evidence <OBS_ID> --would-settle 'The same error in a log from a second region'", "investigation --workspace ./casework objection raise <CONCL_ID> 'The log covers one region only' --scope 'Region coverage' --severity material --would-settle 'The same error in a log from a second region' --dry-run"], "investigation --workspace ./casework review submit <CONCL_ID> --verdict supports --method 'Checked region coverage' --isolation fresh_context_unblinded --answers <OBJ_ID>", OBJECTIONS),
    t!(&["objection", "resolve"], ["investigation --workspace ./casework objection resolve <OBJ_ID> --reason 'The amended scope names the eu region only' --review <REV_ID>", "investigation --workspace ./casework objection resolve <OBJ_ID> --reason 'The second region log shows the same error' --evidence <OBS_ID>"], "investigation --workspace ./casework brief", OBJECTIONS),
    t!(&["objection", "withdraw"], ["investigation --workspace ./casework objection withdraw <OBJ_ID> --reason 'It concerned an earlier statement'"], "investigation --workspace ./casework brief", OBJECTIONS),
    t!(&["objection", "list"], ["investigation --workspace ./casework objection list"], "investigation --workspace ./casework show <OBJ_ID>"),
    t!(&["review", "submit"], ["investigation --workspace ./casework review submit <CONCL_ID> --verdict supports --method 'Re-read the cited log lines' --isolation fresh_context_unblinded --caveat 'One log source' --saw-conclusion yes --new-evidence no", "investigation --workspace ./casework review submit <CONCL_ID> --verdict supports --method 'Checked the objection against the log' --isolation fresh_context_unblinded --answers <OBJ_ID>", "investigation --workspace ./casework review submit <CONCL_ID> --verdict objects --method 'Checked the follow-up against the log' --isolation fresh_context_unblinded --obtainable <OBJ_ID>=yes"], "investigation --workspace ./casework conclusion validate <CONCL_ID> --review <REV_ID>", REVIEWING),
    t!(&["search"], [], "investigation --workspace ./casework show <ID>"),
    t!(&["discover"], [], "investigation --workspace ./casework --case <ID> brief"),
    t!(&["workspace"], ["investigation --workspace ./casework workspace check", "investigation --workspace ./casework workspace doctor"], "investigation --workspace ./casework workspace check"),
    t!(&["workspace", "check"], [], "investigation --workspace ./casework workspace repair index"),
    t!(&["workspace", "repair"], ["investigation --workspace ./casework workspace repair index"], "investigation --workspace ./casework workspace check"),
    t!(&["workspace", "repair", "index"], [], "investigation --workspace ./casework workspace check"),
    t!(&["workspace", "repair", "staging"], [], "investigation --workspace ./casework workspace check"),
    t!(&["workspace", "repair", "journal"], ["investigation --workspace ./casework workspace repair journal --dry-run", "investigation --workspace ./casework workspace repair journal", "investigation --workspace ./casework workspace repair journal --archive ./backup"], "investigation --workspace ./casework workspace check"),
    t!(&["workspace", "doctor"], [], "investigation --workspace ./casework workspace doctor bundle --preview"),
    t!(&["workspace", "doctor", "bundle"], [], "investigation --workspace ./casework workspace check"),
    t!(&["integration"], [], "investigation integration show --target agents-block"),
    t!(&["integration", "show"], [], "investigation integration apply --target agents-block --path AGENTS.md"),
    t!(&["integration", "apply"], [], "investigation integration inspect"),
    t!(&["integration", "remove"], [], "investigation integration inspect"),
    t!(&["integration", "inspect"], [], "investigation docs agents"),
    t!(&["observation"], ["investigation --workspace ./casework observation add 'The log reports 28 seconds' --source <SOURCE_ID> --lines 7 --caveat 'One run of the log'", "investigation --workspace ./casework observation list"], "investigation --workspace ./casework hypothesis add 'STATEMENT'"),
    t!(&["observation", "add"], ["investigation --workspace ./casework observation add 'The log reports 28 seconds' --source <SOURCE_ID> --lines 7 --caveat 'One run of the log'", "investigation --workspace ./casework observation add 'The run timed out' --source <SOURCE_ID> --lines 7 --quote 'waited 28 seconds'", "investigation --workspace ./casework observation add 'Tick takes 27.4 us' --source <SOURCE_ID> --lines 12 --value 27.4 --unit us --validity valid"], "investigation --workspace ./casework hypothesis add 'STATEMENT'", WRITES),
    t!(&["observation", "correct"], ["investigation --workspace ./casework observation correct <OBS_ID> --validity valid --reason 'Checked the line against the run log'", "investigation --workspace ./casework observation correct <OBS_ID> 'The log reports 29 seconds' --quote 'waited 29 seconds' --reason 'Misread the line'"], "investigation --workspace ./casework assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'WHY'", WRITES),
    t!(&["measurement"], ["investigation --workspace ./casework measurement assess <OBS_ID> --validity valid --reason 'The run log shows no dropped samples' --check 'Compared the sample count with the instrument log'"], "investigation --workspace ./casework next"),
    t!(&["measurement", "assess"], ["investigation --workspace ./casework measurement assess <OBS_ID> --validity valid --reason 'The run log shows no dropped samples' --check 'Compared the sample count with the instrument log'", "investigation --workspace ./casework measurement assess <OBS_ID> --validity invalid --reason 'Samples were dropped in the window'"], "investigation --workspace ./casework next", WRITES),
    t!(&["observation", "list"], ["investigation --workspace ./casework observation list"], "investigation --workspace ./casework show <OBS_ID>"),
    t!(&["hypothesis", "list"], ["investigation --workspace ./casework hypothesis list"], "investigation --workspace ./casework show <HYP_ID>"),
    t!(&["assessment", "list"], ["investigation --workspace ./casework assessment list"], "investigation --workspace ./casework show <ASSESS_ID>"),
    t!(&["conclusion", "list"], ["investigation --workspace ./casework conclusion list"], "investigation --workspace ./casework show <CONCL_ID>"),
    t!(&["option", "list"], ["investigation --workspace ./casework option list"], "investigation --workspace ./casework show <OPT_ID>"),
    t!(&["decision", "list"], ["investigation --workspace ./casework decision list"], "investigation --workspace ./casework show <DEC_ID>"),
    t!(&["observation", "retract"], ["investigation --workspace ./casework observation retract <OBS_ID> --reason 'The line is from another run'"], "investigation --workspace ./casework brief", WRITES),
    t!(&["note"], ["investigation --workspace ./casework note add 'Check the clock source' --on <RECORD_ID>"], "investigation --workspace ./casework brief"),
    t!(&["note", "add"], ["investigation --workspace ./casework note add 'Monday batches ran hot; check the setpoint'", "investigation --workspace ./casework note add 'Check the clock source' --on <RECORD_ID>"], "investigation --workspace ./casework brief", WRITES),
    t!(&["case"], ["investigation --workspace ./casework case list", "investigation --workspace ./casework case new 'Request latency'"], "investigation --workspace ./casework case list"),
    t!(&["case", "new"], ["investigation --workspace ./casework case new 'Request latency'"], "investigation --workspace ./casework source add ./results.log"),
    t!(&["case", "list"], [], "investigation --workspace ./casework --case <CASE_ID> brief"),
    t!(&["case", "finish"], ["investigation --workspace ./casework case finish"], "investigation --workspace ./casework batch finish.txt --atomic --dry-run"),
    t!(&["case", "close"], ["investigation --workspace ./casework case close --outcome answered --reason 'Migration 0042 broke the deploy' --retrospective-ref <RETRO_ID>", "investigation --workspace ./casework case close --outcome answered --reason 'One log line settled it' --retrospective-waived 'One-file case'"], "investigation --workspace ./casework case list"),
    t!(&["case", "pause"], ["investigation --workspace ./casework case pause --reason 'Waiting for the vendor log'"], "investigation --workspace ./casework case reopen --reason 'The vendor log arrived'"),
    t!(&["case", "reopen"], ["investigation --workspace ./casework case reopen --reason 'The vendor log arrived'"], "investigation --workspace ./casework brief"),
    t!(&["hypothesis"], ["investigation --workspace ./casework hypothesis add 'The migration ran twice'"], "investigation --workspace ./casework assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'WHY'"),
    t!(&["hypothesis", "add"], ["investigation --workspace ./casework hypothesis add 'The migration ran twice' --falsifier 'Only one migration run is logged'"], "investigation --workspace ./casework assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'WHY'", WRITES),
    t!(&["hypothesis", "amend"], ["investigation --workspace ./casework hypothesis amend <HYP_ID> --statement 'Migration 0042 ran twice' --reason 'Narrowed to one migration'"], "investigation --workspace ./casework brief", WRITES),
    t!(&["hypothesis", "dispose"], ["investigation --workspace ./casework hypothesis dispose <HYP_ID> --lifecycle rejected_within_scope --reason 'The log shows one run' --evidence <OBS_ID>", "investigation --workspace ./casework hypothesis dispose <HYP_ID> --lifecycle active --reason 'The assessment that ruled it out was retracted' --evidence <ASSESS_ID>"], "investigation --workspace ./casework next", WRITES),
    t!(&["option"], ["investigation --workspace ./casework option add 'Roll back to v2.3.0'"], "investigation --workspace ./casework option criterion 'Downtime' --kind soft --direction lower --scale 'Minutes of downtime' --unit min"),
    t!(&["option", "add"], ["investigation --workspace ./casework option add 'Roll back to v2.3.0' --tradeoff 'Loses the new region column'"], "investigation --workspace ./casework option criterion 'Downtime' --kind soft --direction lower --scale 'Minutes of downtime' --unit min", WRITES),
    t!(&["option", "amend"], ["investigation --workspace ./casework option amend <OPT_ID> --description 'Roll back to v2.3.0 tonight' --reason 'Timed'"], "investigation --workspace ./casework brief", WRITES),
    t!(&["option", "dispose"], ["investigation --workspace ./casework option dispose <OPT_ID> --lifecycle ruled_out --reason 'Too much downtime' --criterion <CRIT_ID>"], "investigation --workspace ./casework next", WRITES),
    t!(&["option", "criterion"], ["investigation --workspace ./casework option criterion 'Downtime' --kind soft --direction lower --scale 'Minutes of downtime' --unit min", "investigation --workspace ./casework option criterion 'Tick latency' --kind hard --direction lower --unit us --at-most 20"], "investigation --workspace ./casework option compare <OPT_ID> --criterion <CRIT_ID> --outcome meets --reason 'WHY'", WRITES),
    t!(&["option", "compare"], ["investigation --workspace ./casework option compare <OPT_ID> --criterion <CRIT_ID> --outcome meets --reason 'Rollback takes two minutes' --evidence <OBS_ID>", "investigation --workspace ./casework option compare <OPT_ID> --criterion <CRIT_ID> --measured-by <OBS_ID> --reason 'p99 from the bench log'"], "investigation --workspace ./casework decision propose <OPT_ID> --consequence 'Region data waits for the fix' --reopen-trigger 'The fix ships'", WRITES),
    t!(&["assessment"], ["investigation --workspace ./casework assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'The error names the column' --caveat 'One log'", "investigation --workspace ./casework assessment add <HYP_ID> --relation contradicts --evidence <OBS_ID> --reason 'Only one run is logged'"], "investigation --workspace ./casework conclusion add 'ANSWER' --support <OBS_ID> --scope 'SCOPE'", RELATIONS),
    t!(&["assessment", "add"], ["investigation --workspace ./casework assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'The error names the column' --caveat 'One log'", "investigation --workspace ./casework assessment add <HYP_ID> --relation contradicts --evidence <OBS_ID> --reason 'Only one run is logged'"], "investigation --workspace ./casework conclusion add 'ANSWER' --support <OBS_ID> --scope 'SCOPE'", RELATIONS),
    t!(&["assessment", "supersede"], ["investigation --workspace ./casework assessment supersede <ASSESS_ID> --relation supports --evidence <OBS_ID> --reason 'The corrected log still names the column' --why 'The observation was corrected'"], "investigation --workspace ./casework next", WRITES),
    t!(&["assessment", "retract"], ["investigation --workspace ./casework assessment retract <ASSESS_ID> --reason 'The observation was retracted'"], "investigation --workspace ./casework next", WRITES),
    t!(&["conclusion"], ["investigation --workspace ./casework conclusion add 'Migration 0042 broke the deploy' --support <OBS_ID> --scope 'The 14:02 deploy' --confirms <HYP_ID> --rules-out <RIVAL_HYP_ID>"], "investigation --workspace ./casework conclusion request-review <CONCL_ID>"),
    t!(&["conclusion", "add"], ["investigation --workspace ./casework conclusion add 'Migration 0042 broke the deploy' --support <OBS_ID> --scope 'The 14:02 deploy' --caveat 'One deploy log' --confirms <HYP_ID> --rules-out <RIVAL_HYP_ID> --would-change 'A failed deploy without migration 0042'"], "investigation --workspace ./casework conclusion request-review <CONCL_ID>", CONCLUSION),
    t!(&["conclusion", "amend"], ["investigation --workspace ./casework conclusion amend <CONCL_ID> --scope 'The 14:02 deploy only' --reason 'Narrowed to the retained log'", "investigation --workspace ./casework conclusion amend <CONCL_ID> --rules-out <RIVAL_HYP_ID> --reason 'The rerun rules out the cache'"], "investigation --workspace ./casework brief", CONCLUSION),
    t!(&["conclusion", "request-review"], ["investigation --workspace ./casework conclusion request-review <CONCL_ID>"], "investigation --workspace ./casework review packet <CONCL_ID>", WRITES),
    t!(&["conclusion", "validate"], ["investigation --workspace ./casework conclusion validate <CONCL_ID> --review <REV_ID>"], "investigation --workspace ./casework brief", WRITES),
    t!(&["conclusion", "supersede"], ["investigation --workspace ./casework conclusion supersede <CONCL_ID> --by <NEW_CONCL_ID> --reason 'The later answer names both factors'"], "investigation --workspace ./casework next", SUPERSEDE),
    t!(&["conclusion", "retract"], ["investigation --workspace ./casework conclusion retract <CONCL_ID> --reason 'The log it rested on came from another host' --evidence <OBS_ID>"], "investigation --workspace ./casework next", RETRACT),
    t!(&["question"], ["investigation --workspace ./casework question resolve --answer 'Migration 0042 broke the deploy' --evidence <CONCL_ID>", "investigation --workspace ./casework question list"], "investigation --workspace ./casework retrospective draft"),
    t!(&["question", "add"], ["investigation --workspace ./casework question add 'Why did only the eu region fail?' --parent <Q_ID>"], "investigation --workspace ./casework hypothesis add 'STATEMENT' --question <Q_ID>", WRITES),
    t!(&["question", "resolve"], ["investigation --workspace ./casework question resolve --answer 'Migration 0042 broke the deploy' --evidence <CONCL_ID>", "investigation --workspace ./casework question resolve <Q_ID> --disposition inconclusive --reason 'The log covers one run only'", "investigation --workspace ./casework question resolve <Q_ID> --disposition deferred --reason 'Waiting for the vendor log'"], "investigation --workspace ./casework retrospective draft", QUESTION_RESOLVE),
    t!(&["question", "list"], ["investigation --workspace ./casework question list"], "investigation --workspace ./casework question resolve <Q_ID> --answer 'ANSWER' --evidence <CONCL_ID>"),
    t!(&["decision"], ["investigation --workspace ./casework decision propose <OPT_ID> --consequence 'Region data waits for the fix' --reopen-trigger 'The fix ships'"], "investigation --workspace ./casework review packet <DEC_ID>"),
    t!(&["decision", "propose"], ["investigation --workspace ./casework decision propose <OPT_ID> --consequence 'Region data waits for the fix' --reopen-trigger 'The fix ships' --hard-condition <CRIT_ID>='Measured once; accepted for now'", "investigation --workspace ./casework decision propose --defer 'Await the vendor log' --consequence 'The deploy stays rolled back' --reopen-trigger 'The log arrives'"], "investigation --workspace ./casework review packet <DEC_ID>", WRITES),
    t!(&["decision", "accept"], ["investigation --workspace ./casework --actor DECIDER decision accept <DEC_ID>", "investigation --workspace ./casework decision accept <DEC_ID> --self 'within my delegated authority'", "investigation --workspace ./casework decision accept <DEC_ID> --review <REV_ID>"], "investigation --workspace ./casework brief", WRITES),
];

fn has_label(text: &str, label: &str) -> bool {
    text.lines()
        .any(|line| line.trim_start().starts_with(label))
}

fn teach_one(command: Command, entry: &Teach) -> Command {
    let mut text = command
        .get_after_help()
        .map(ToString::to_string)
        .unwrap_or_default();
    if !entry.note.is_empty() {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(entry.note);
    }
    if !has_label(&text, "Example") && !entry.examples.is_empty() {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str("Examples:");
        for example in entry.examples {
            text.push_str("\n  ");
            text.push_str(example);
        }
    }
    if !has_label(&text, "Next:") {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str("Next: ");
        text.push_str(entry.next);
    }
    command.after_help(text)
}

fn apply(command: Command, entry: &Teach, depth: usize) -> Command {
    match entry.path.get(depth) {
        None => teach_one(command, entry),
        Some(name) => command.mut_subcommand(*name, |sub| apply(sub, entry, depth + 1)),
    }
}

/// Add the missing examples and next-step lines to a command tree.
pub(crate) fn teach(root: Command) -> Command {
    TEACH.iter().fold(root, |root, entry| apply(root, entry, 0))
}

/// The live command tree: the clap commands, the catalog shortcuts and the
/// teaching tail of each command's help.
pub(crate) fn command_tree() -> Command {
    use clap::CommandFactory;
    let root = teach(crate::shortcuts::augment(crate::Cli::command()));
    let template = crate::root_template(&root, false);
    root.help_template(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_names_a_command_of_the_tree() {
        let root = command_tree();
        for entry in TEACH {
            let mut command = &root;
            for name in entry.path {
                command = command
                    .find_subcommand(name)
                    .unwrap_or_else(|| panic!("no command {:?}", entry.path));
            }
            assert!(
                command.get_after_help().is_some(),
                "{:?} gained no help",
                entry.path
            );
        }
    }
}
