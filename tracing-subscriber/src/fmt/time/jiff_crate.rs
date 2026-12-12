use crate::fmt::{format::Writer, time::FormatTime};
use jiff::{fmt::temporal::DateTimePrinter, fmt::StdFmtWrite, tz::TimeZone, Timestamp};
use std::fmt;

/// Formats the current UTC time using Jiff.
///
/// The default timer writes an RFC 3339 timestamp with a `Z` suffix.
///
/// ```
/// use tracing_subscriber::fmt::time::JiffUtc;
///
/// let subscriber = tracing_subscriber::fmt().with_timer(JiffUtc::default()).finish();
/// ```
#[derive(Debug)]
pub struct JiffUtc {
    printer: DateTimePrinter,
}

impl JiffUtc {
    /// Returns a UTC timer with the given Jiff printer configuration.
    pub const fn new(printer: DateTimePrinter) -> Self {
        Self { printer }
    }
}

impl Default for JiffUtc {
    fn default() -> Self {
        Self::new(DateTimePrinter::new())
    }
}

impl FormatTime for JiffUtc {
    fn format_time(&self, w: &mut Writer<'_>) -> fmt::Result {
        self.printer
            .print_timestamp(&Timestamp::now(), StdFmtWrite(w))
            .map_err(|_| fmt::Error)
    }
}

/// Formats the current time in a time zone using Jiff.
///
/// The default timer uses the system time zone at construction, or UTC if
/// Jiff cannot determine it. The output includes the UTC offset and time zone
/// annotation, for example `2025-05-04T08:30:00-04:00[America/New_York]`.
///
/// ```
/// use jiff::{fmt::temporal::DateTimePrinter, tz::TimeZone};
/// use tracing_subscriber::fmt::time::JiffZoned;
///
/// const PRINTER: DateTimePrinter = DateTimePrinter::new().precision(Some(3));
/// let timer = JiffZoned::new(TimeZone::system(), PRINTER);
/// let subscriber = tracing_subscriber::fmt().with_timer(timer).finish();
/// ```
#[derive(Debug)]
pub struct JiffZoned {
    time_zone: TimeZone,
    printer: DateTimePrinter,
}

impl JiffZoned {
    /// Returns a timer with the given time zone and Jiff printer configuration.
    pub const fn new(time_zone: TimeZone, printer: DateTimePrinter) -> Self {
        Self { time_zone, printer }
    }
}

impl Default for JiffZoned {
    fn default() -> Self {
        Self::new(TimeZone::system(), DateTimePrinter::new())
    }
}

impl FormatTime for JiffZoned {
    fn format_time(&self, w: &mut Writer<'_>) -> fmt::Result {
        let now = Timestamp::now().to_zoned(self.time_zone.clone());
        self.printer
            .print_zoned(&now, StdFmtWrite(w))
            .map_err(|_| fmt::Error)
    }
}
