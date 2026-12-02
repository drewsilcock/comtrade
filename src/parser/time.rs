use crate::{ComtradeParser, ParseError, ParseResult, SamplingRate};
use chrono::FixedOffset;

impl ComtradeParser {
    /// Calculate the true value of the timestamp from the in-file value, using the
    /// sampling information if possible, otherwise the in-data timestamp values
    /// along with relevant multiplicative factors from configuration file. This
    /// does *not* include the skew, which needs to be done on a per-channel basis.
    pub(super) fn real_time(&self, sample_number: u32, timestamp: Option<u32>) -> ParseResult<f64> {
        if sample_number == 0 {
            return Err(ParseError::new("sample number cannot be zero".to_string()));
        }

        if !self.is_timestamp_critical {
            return self.time_from_sampling_rates(sample_number);
        }

        match timestamp {
            Some(ts_value) => {
                let multiplier = self.builder.timestamp_multiplication_factor.unwrap_or(1.0);
                ParseResult::Ok(ts_value as f64 * self.ts_base_unit * multiplier)
            }
            None => ParseResult::Err(ParseError::new(format!(
                "timestamp is critical but not present in sample number {}",
                sample_number
            ))),
        }
    }

    /// Time of `sample_number` (1-based) relative to the first sample, from the
    /// sampling rate sections in the configuration.
    ///
    /// Sample 1 is at `t = 0` and every following sample `k` comes one period of
    /// *its own* section after sample `k - 1`, i.e. `t(n) = sum_{k=2..=n} 1 / rate(k)`.
    /// The sum is taken per section (count of samples / rate), so there is no
    /// per-sample accumulation drift. Samples beyond the last `endsamp` keep using
    /// the last section's rate.
    fn time_from_sampling_rates(&self, sample_number: u32) -> ParseResult<f64> {
        let sampling_rates: &Vec<SamplingRate> =
            self.builder.sampling_rates.as_ref().ok_or_else(|| {
                ParseError::new(
                    "sampling rates not available; cfg file may not have been parsed yet"
                        .to_string(),
                )
            })?;

        if sampling_rates.is_empty() {
            return Err(ParseError::new(format!(
                "could not determine sampling rate for sample number {}",
                sample_number
            )));
        }

        let n = u64::from(sample_number);
        let last_idx = sampling_rates.len() - 1;
        let mut elapsed = 0.0_f64;
        let mut prev_end: u64 = 0;

        for (idx, rate) in sampling_rates.iter().enumerate() {
            let section_end = if idx == last_idx {
                n.max(u64::from(rate.end_sample_number))
            } else {
                u64::from(rate.end_sample_number)
            };
            // Samples of this section that lie in 2..=n.
            let lo = (prev_end + 1).max(2);
            let hi = section_end.min(n);
            if hi >= lo {
                if rate.rate_hz <= 0.0 {
                    return Err(ParseError::new(format!(
                        "sampling rate {} Hz is not usable for sample number {}",
                        rate.rate_hz, sample_number
                    )));
                }
                elapsed += (hi - lo + 1) as f64 / rate.rate_hz;
            }
            if section_end >= n {
                break;
            }
            prev_end = prev_end.max(section_end);
        }

        Ok(elapsed)
    }
}

/// Parse COMTRADE time offset format into chrono struct.
///
/// COMTRADE format looks like:
///   - "-4" meaning 4 hours west of UTC
///   - "+10h30" meaning 10 hours and 30 minutes east of UTC.
///   - "-7h15" meaning 7 hours and 15 minutes west of UTC.
///   - "0" meaning same as UTC.
///
/// "Not applicable" is a valid value for this, represents in the COMTRADE file
/// as `x` - this is given the value of `None` here.
pub fn parse_time_offset(offset_str: &str) -> ParseResult<Option<FixedOffset>> {
    let time_value = offset_str.trim();

    // Special value indicating offset field does not apply.
    if time_value.to_lowercase() == "x" {
        return Ok(None);
    }

    let maybe_hours = time_value.parse::<i32>();

    if let Ok(hours) = maybe_hours {
        // Offset specified just as number of hours, e.g. "-4", "+10", "0".
        let total_offset = hours * 3600;
        let offset = FixedOffset::east_opt(total_offset)
            .ok_or_else(|| ParseError::new(format!("time offset out of bounds: {}", time_value)))?;
        return Ok(Some(offset));
    }

    // Offset specified as number + minutes, e.g. "-7h15", "+9h45".
    let time_split: Vec<&str> = time_value.split('h').collect();
    if time_split.len() != 2 {
        return Err(ParseError::new(format!(
            "invalid time offset on line: {}",
            time_value,
        )));
    }

    let hours = time_split[0].trim().parse::<i32>().map_err(|_| {
        ParseError::new(format!(
            "invalid hour offset in time offset: {} in {}",
            time_split[0], time_value,
        ))
    })?;
    let minutes = time_split[1].trim().parse::<i32>().map_err(|_| {
        ParseError::new(format!(
            "invalid minute offset in time offset: {} in {}",
            time_split[1], time_value,
        ))
    })?;

    // Determine the sign of the overall offset from the leading '+'/'-' character,
    // not from the parsed hours value — this handles offsets like "+0h30" (UTC+0:30)
    // where hours is 0 and the sign would otherwise be lost.
    let total_offset = if time_value.starts_with('-') {
        hours * 3600 - minutes * 60
    } else {
        hours * 3600 + minutes * 60
    };

    let offset = FixedOffset::east_opt(total_offset)
        .ok_or_else(|| ParseError::new(format!("time offset out of bounds: {}", time_value)))?;

    Ok(Some(offset))
}
