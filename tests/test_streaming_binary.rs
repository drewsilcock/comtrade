use std::cell::Cell;
use std::io::{self, BufRead, Cursor, Read};
use std::rc::Rc;

use comtrade::{Comtrade, ComtradeParserBuilder, DataFormat, ParseResult};

const CFG: &str = "Station,Recorder,1999\n2,1A,1D\n1,IA,A,CT,A,0.5,1,0,-2147483648,2147483647,100,5,P\n1,D1,,CT,0\n50\n1\n1000,2\n01/01/2024,00:00:00.000000\n01/01/2024,00:00:00.001000\n";

struct Input<'a> {
    inner: Cursor<&'a [u8]>,
    limited: bool,
    bytes_read: Rc<Cell<usize>>,
}

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.limited && buf.len() > 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a bounded binary read",
            ));
        }
        let len = if self.limited {
            buf.len().min(1)
        } else {
            buf.len()
        };
        let n = self.inner.read(&mut buf[..len])?;
        self.bytes_read.set(self.bytes_read.get() + n);
        Ok(n)
    }
}

impl BufRead for Input<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.inner.fill_buf()
    }

    fn consume(&mut self, amount: usize) {
        self.inner.consume(amount);
    }
}

fn parse(format: &str, dat: &[u8], bytes_read: &Rc<Cell<usize>>) -> ParseResult<Comtrade> {
    let cfg = format!("{CFG}{format}\n1\n");
    ComtradeParserBuilder::new()
        .cfg_file(Input {
            inner: Cursor::new(cfg.as_bytes()),
            limited: false,
            bytes_read: Rc::default(),
        })
        .dat_file(Input {
            inner: Cursor::new(dat),
            limited: true,
            bytes_read: Rc::clone(bytes_read),
        })
        .build()
        .parse()
}

fn scans(analog: [&[u8]; 2]) -> Vec<u8> {
    let mut dat = Vec::new();
    for (i, value) in analog.iter().enumerate() {
        dat.extend_from_slice(&(i as u32 + 1).to_le_bytes());
        dat.extend_from_slice(&(i as u32 * 1000).to_le_bytes());
        dat.extend_from_slice(value);
        dat.extend_from_slice(&(i as u16).to_le_bytes());
    }
    dat
}

#[test]
fn separate_binary_formats_accept_short_reads_without_buffering_the_whole_input() {
    let cases = [
        (
            "BINARY",
            DataFormat::Binary16,
            scans([&4_i16.to_le_bytes(), &(-6_i16).to_le_bytes()]),
            [3.0, -2.0],
        ),
        (
            "BINARY32",
            DataFormat::Binary32,
            scans([&65_538_i32.to_le_bytes(), &(-65_540_i32).to_le_bytes()]),
            [32_770.0, -32_769.0],
        ),
        (
            "FLOAT32",
            DataFormat::Float32,
            scans([&3.5_f32.to_le_bytes(), &(-6.5_f32).to_le_bytes()]),
            [2.75, -2.25],
        ),
    ];

    for (format, data_format, mut dat, analog) in cases {
        let expected_bytes = dat.len();
        dat.extend_from_slice(&[0xaa; 64]);
        let bytes_read = Rc::default();
        let record = parse(format, &dat, &bytes_read).unwrap();
        assert_eq!(record.data_format, data_format);
        assert_eq!(record.sample_numbers, [1, 2]);
        assert_eq!(record.timestamps, [0.0, 0.001]);
        assert_eq!(record.analog_channels[0].data, analog);
        assert_eq!(record.status_channels[0].data, [0, 1]);
        assert_eq!(bytes_read.get(), expected_bytes);
    }
}

#[test]
fn truncated_binary_scan_returns_an_error() {
    let mut dat = scans([&4_i16.to_le_bytes(), &(-6_i16).to_le_bytes()]);
    dat.pop();
    let result = parse("BINARY", &dat, &Rc::default());
    assert!(result.is_err());
    let error = result.err().unwrap();
    assert!(format!("{error:?}").contains("unable to read binary scan 2"));
}
