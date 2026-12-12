#![cfg(feature = "jiff")]

use jiff::{fmt::temporal::DateTimePrinter, tz, Timestamp, Zoned};
use tracing_subscriber::fmt::{
    format::Writer,
    time::{FormatTime, JiffUtc, JiffZoned},
};

#[test]
fn utc_timestamp() {
    let mut output = String::new();
    JiffUtc::default()
        .format_time(&mut Writer::new(&mut output))
        .unwrap();
    assert!(output.ends_with('Z'));
    assert!(output.parse::<Timestamp>().is_ok());
}

#[test]
fn zoned_timestamp_honors_zone_and_precision() {
    const PRINTER: DateTimePrinter = DateTimePrinter::new().precision(Some(3));
    let offset = tz::offset(5);
    let timer = JiffZoned::new(tz::TimeZone::fixed(offset), PRINTER);
    let mut output = String::new();
    timer.format_time(&mut Writer::new(&mut output)).unwrap();
    assert_eq!(output.parse::<Zoned>().unwrap().offset(), offset);
    assert_eq!(output.split_once('+').unwrap().0.len(), 23);
}
