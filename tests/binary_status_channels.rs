use comtrade::{ComtradeParserBuilder, DataFormat};
use std::fmt::Write;
use std::io::Cursor;

#[test]
fn binary_status_samples_cross_word_boundary_and_preserve_normal_status() {
    let mut cfg = String::from(
        "Station,Recorder,1999\n18,1A,17D\n1,IA,A,CT,A,0.5,1,0,-32768,32767,100,5,P\n",
    );
    for channel in 1..=17 {
        let normal = if channel == 16 { 1 } else { 0 };
        writeln!(cfg, "{channel},D{channel},,CT,{normal}").unwrap();
    }
    cfg.push_str(
        "50\n1\n1000,3\n01/01/2024,00:00:00.000000\n01/01/2024,00:00:00.001000\nBINARY\n1\n",
    );

    // D16 occupies bit 15 of the first word; D17 starts the second word.
    let scans = [
        (1_u32, 0_u32, 4_i16, [0x8000_u16, 0x0000]),
        (2, 1000, -6, [0x0000, 0x0001]),
        (3, 2000, 0, [0x8001, 0x0001]),
    ];
    let mut dat = Vec::new();
    for (sample, timestamp, analog, status_words) in scans {
        dat.extend_from_slice(&sample.to_le_bytes());
        dat.extend_from_slice(&timestamp.to_le_bytes());
        dat.extend_from_slice(&analog.to_le_bytes());
        for word in status_words {
            dat.extend_from_slice(&word.to_le_bytes());
        }
    }

    let record = ComtradeParserBuilder::new()
        .cfg_file(Cursor::new(cfg.into_bytes()))
        .dat_file(Cursor::new(dat))
        .build()
        .parse()
        .unwrap();

    assert_eq!(record.data_format, DataFormat::Binary16);
    assert_eq!(record.sample_numbers, [1, 2, 3]);
    assert_eq!(record.analog_channels[0].data, [3.0, -2.0, 1.0]);
    assert_eq!(record.status_channels.len(), 17);
    assert_eq!(record.status_channels[0].data, [0, 0, 1]);
    let d16 = &record.status_channels[15];
    let d17 = &record.status_channels[16];
    assert_eq!((d16.index, d16.normal_status_value), (16, 1));
    assert_eq!((d17.index, d17.normal_status_value), (17, 0));
    assert_eq!(d16.data, [1, 0, 1]);
    assert_eq!(d17.data, [0, 1, 1]);
}
