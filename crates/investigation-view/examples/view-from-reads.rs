//! Development aid: build the view of a saved reads file (the prototype's
//! `--dump` format) and write it as JSON.
//!
//!     cargo run -p investigation-view --example view-from-reads -- READS.json OUT.json [WORKSPACE]

fn main() {
    let mut args = std::env::args().skip(1);
    let usage = "usage: view-from-reads READS.json OUT.json [WORKSPACE]";
    let path = args.next().expect(usage);
    let out = args.next().expect(usage);
    let workspace = args.next().unwrap_or_else(|| "./casework".into());
    let bytes = std::fs::read(&path).expect("read the reads file");
    let reads: investigation_view::Reads =
        serde_json::from_slice(&bytes).expect("parse the reads file");
    let options = investigation_view::Options {
        display_workspace: workspace,
    };
    let view = investigation_view::build(&reads, &options);
    let text = serde_json::to_string_pretty(&view).expect("serialize the view");
    std::fs::write(out, text).expect("write the view");
}
