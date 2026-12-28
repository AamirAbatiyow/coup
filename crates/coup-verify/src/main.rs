use coup_verify::explore::{explore_bfs, ExploreConfig};
use coup_verify::scenarios::{adversarial_starts, reduced_deck_starts};

fn main() {
    let reduced = reduced_deck_starts(20);
    let report = explore_bfs(&reduced, ExploreConfig::exhaustive("reduced-deck"));
    println!("{}", report.summary_line());
    if !report.ok() {
        for failure in &report.failures {
            eprintln!("{:?}: {}", failure.invariant, failure.message);
        }
        std::process::exit(1);
    }
    for (label, start) in adversarial_starts() {
        let report = explore_bfs(&[start], ExploreConfig::bounded(label, 80_000, Some(12)));
        println!("{}", report.summary_line());
        if !report.ok() {
            for failure in &report.failures {
                eprintln!("{:?}: {}", failure.invariant, failure.message);
            }
            std::process::exit(1);
        }
    }
}
