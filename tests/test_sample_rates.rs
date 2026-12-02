//! Timestamp calculation from the sampling-rate section of the `.cfg` file.

use comtrade::{Comtrade, ComtradeParserBuilder};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

const DIR: &str = "./tests/comtrade_files/sample_rates";

fn parse(name: &str) -> Comtrade {
    let dir = Path::new(DIR);
    let cfg = File::open(dir.join(format!("{name}.cfg"))).expect("open cfg");
    let dat = File::open(dir.join(format!("{name}.dat"))).expect("open dat");
    ComtradeParserBuilder::new()
        .cfg_file(BufReader::new(cfg))
        .dat_file(BufReader::new(dat))
        .build()
        .parse()
        .expect("parse")
}

fn assert_times(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "timestamps: {actual:?}");
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() < 1e-12, "timestamp {i}: {a} != {e}");
    }
}

/// Two sampling-rate sections: 1000 Hz up to sample 2, then 100 Hz up to sample 4.
/// Each sample comes one period of its own section after the previous one, so the
/// gap before sample 3 is 10 ms. Previously the current section's rate was applied
/// to the whole recording and sample 3 landed at 20 ms.
#[test]
fn multiple_sampling_rates_accumulate_per_section() {
    let comtrade = parse("multi_rate");
    assert_times(&comtrade.timestamps, &[0.0, 0.001, 0.011, 0.021]);
}

/// `nrates = 1` followed by `0,endsamp` is how many recorders say "no fixed rate,
/// use the timestamps in the data file". This used to divide by zero and produce
/// NaN / infinite timestamps.
#[test]
fn zero_sampling_rate_uses_timestamps_from_data() {
    let comtrade = parse("zero_rate_timestamps");
    // Timestamps in the .dat are in microseconds (6-digit start time precision).
    assert_times(&comtrade.timestamps, &[0.0, 0.000_25, 0.000_5, 0.001_25]);
}
