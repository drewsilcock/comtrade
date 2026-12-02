//! Corrupt counts and sizes in the configuration must produce an `Err`, never a
//! panic or an allocation failure that aborts the process. Each fixture holds one
//! value that used to be used directly as an allocation size.

use comtrade::{ComtradeParserBuilder, ParseResult};
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;

const DIR: &str = "./tests/comtrade_files/robustness";

fn open(name: &str) -> BufReader<File> {
    BufReader::new(File::open(Path::new(DIR).join(name)).expect("open fixture"))
}

fn parse_cfg_dat(cfg: &str, dat: impl std::io::BufRead + 'static) -> ParseResult<()> {
    ComtradeParserBuilder::new()
        .cfg_file(open(cfg))
        .dat_file(dat)
        .build()
        .parse()
        .map(|_| ())
}

/// `endsamp = 4294967295` with a two-record Binary16 data file. Used to request
/// 34 GB up front and abort.
#[test]
fn huge_endsamp_is_an_error_not_an_abort() {
    let result = parse_cfg_dat("huge_endsamp.cfg", open("huge_endsamp.dat"));
    assert!(result.is_err());
}

/// `nrates = -1`. Used to be read as an i32, cast to `usize::MAX` and panic with
/// "capacity overflow".
#[test]
fn negative_nrates_is_an_error_not_a_panic() {
    let result = parse_cfg_dat("negative_nrates.cfg", Cursor::new(""));
    assert!(result.is_err());
}

/// An analog channel count of 99999999999999999. Used to panic with
/// "capacity overflow"; now it runs into the end of the file.
#[test]
fn huge_channel_count_is_an_error_not_a_panic() {
    let result = parse_cfg_dat("huge_analog_count.cfg", Cursor::new(""));
    assert!(result.is_err());
}

/// A `.cff` whose binary DAT header declares 999999999999999 bytes but holds
/// 42. Used to allocate the declared size up front and abort.
#[test]
fn huge_cff_binary_size_is_an_error_not_an_abort() {
    let result = ComtradeParserBuilder::new()
        .cff_file(open("huge_dat_size.cff"))
        .build()
        .parse();
    let err = result.expect_err("declared size larger than the file must fail");
    assert!(
        err.to_string().contains("only 42 are present"),
        "unexpected error: {err}"
    );
}
