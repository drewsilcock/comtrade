//! Samples marked as missing by the recorder must come back as NaN, not as scaled
//! sentinel values (which look like a real fault spike).
//!
//! All fixtures have two analog channels: VA (`a = 0.5`, `b = 1.0`) and
//! VB (`a = 2.0`, `b = 0.0`), plus one status channel.

use comtrade::{Comtrade, ComtradeParserBuilder};
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;

const DIR: &str = "./tests/comtrade_files/missing_data";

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

/// `None` means the value must be NaN (missing).
fn assert_values(actual: &[f64], expected: &[Option<f64>]) {
    assert_eq!(actual.len(), expected.len(), "values: {actual:?}");
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        match e {
            Some(e) => assert!((a - e).abs() < 1e-9, "value {i}: {a} != {e}"),
            None => assert!(a.is_nan(), "value {i}: expected NaN (missing), got {a}"),
        }
    }
}

/// Binary16: 0x8000 marks a missing sample; -32767 is still a valid value.
#[test]
fn binary16_missing_marker_is_nan() {
    let c = parse("binary16");
    assert_values(&c.analog_channels[0].data, &[Some(6.0), None, Some(7.0)]);
    assert_values(
        &c.analog_channels[1].data,
        &[Some(40.0), Some(-65534.0), None],
    );
    assert_eq!(c.status_channels[0].data, vec![0, 1, 0]);
    assert!(c.analog_channels[0].value(1).unwrap().is_nan());
}

/// Binary32: 0x80000000 marks a missing sample; -2147483647 is still a valid value.
/// This is also the first regression test for the Binary32 reader.
#[test]
fn binary32_missing_marker_is_nan() {
    let c = parse("binary32");
    assert_values(&c.analog_channels[0].data, &[Some(6.0), None, Some(7.0)]);
    assert_values(
        &c.analog_channels[1].data,
        &[Some(40.0), Some(-4_294_967_294.0), None],
    );
    assert_eq!(c.status_channels[0].data, vec![0, 1, 0]);
    assert_eq!(c.timestamps, vec![0.0, 0.001, 0.002]);
}

/// ASCII, 1999 revision: 99999 marks a missing sample.
#[test]
fn ascii_1999_missing_marker_is_nan() {
    let c = parse("ascii_1999");
    assert_values(&c.analog_channels[0].data, &[Some(6.0), None, Some(7.0)]);
    assert_values(&c.analog_channels[1].data, &[Some(40.0), Some(42.0), None]);
}

/// ASCII, 2013 revision: an empty field marks a missing sample (this used to fail
/// the whole parse).
#[test]
fn ascii_2013_empty_field_is_nan() {
    let c = parse("ascii_2013");
    assert_values(&c.analog_channels[0].data, &[Some(6.0), None, Some(7.0)]);
    assert_values(&c.analog_channels[1].data, &[Some(40.0), Some(42.0), None]);
}

/// In 2013 files 99999 is not reserved, so it must be scaled like any other value.
#[test]
fn ascii_2013_treats_99999_as_a_value() {
    let cfg = File::open(Path::new(DIR).join("ascii_2013.cfg")).expect("open cfg");
    let c = ComtradeParserBuilder::new()
        .cfg_file(BufReader::new(cfg))
        .dat_file(Cursor::new(
            "1,0,99999,20,0\n2,1000,11,21,0\n3,2000,12,22,0\n",
        ))
        .build()
        .parse()
        .expect("parse");
    assert_values(
        &c.analog_channels[0].data,
        &[Some(50000.5), Some(6.5), Some(7.0)],
    );
}
