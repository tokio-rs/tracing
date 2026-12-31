//! A `MakeVisitor` wrapper that truncates formatted field values.
//!
//! This can be used to prevent long field values from making log output
//! difficult to read.
use super::{MakeVisitor, VisitFmt, VisitOutput};
use alloc::string::String;
use core::fmt::{self, Write};
use tracing_core::field::{Field, Visit};

/// A `MakeVisitor` wrapper that truncates formatted field values to a maximum
/// length.
///
/// When a field value's formatted representation exceeds the configured limit,
/// it is truncated to `max_len` characters and a `...` suffix is appended.
///
/// This wrapper is intended for use with field formatters such as
/// [`DefaultFields`], and can be applied via [`MakeExt::truncated`].
///
/// # Examples
///
/// ```
/// # #[cfg(feature = "fmt")]
/// # {
/// use tracing_subscriber::field::MakeExt;
/// use tracing_subscriber::fmt::format::DefaultFields;
///
/// let fields = DefaultFields::new().truncated(64);
/// # drop(fields);
/// # }
/// ```
///
/// [`DefaultFields`]: crate::fmt::format::DefaultFields
/// [`MakeExt::truncated`]: super::MakeExt::truncated
#[derive(Debug, Clone)]
pub struct Truncated<V> {
    inner: V,
    max_len: usize,
}

impl<V> Truncated<V> {
    /// Wraps `inner` so that formatted field values longer than `max_len`
    /// characters are truncated.
    pub fn new(inner: V, max_len: usize) -> Self {
        Self { inner, max_len }
    }

    /// Returns a reference to the wrapped visitor factory.
    pub fn inner(&self) -> &V {
        &self.inner
    }

    /// Returns the maximum number of characters to which field values are
    /// truncated.
    pub fn max_len(&self) -> usize {
        self.max_len
    }
}

impl<T, V> MakeVisitor<T> for Truncated<V>
where
    V: MakeVisitor<T>,
{
    type Visitor = TruncatedVisitor<V::Visitor>;

    #[inline]
    fn make_visitor(&self, target: T) -> Self::Visitor {
        TruncatedVisitor {
            inner: self.inner.make_visitor(target),
            max_len: self.max_len,
        }
    }
}

/// A visitor wrapper that truncates formatted field values.
///
/// This type is returned by [`Truncated`]'s [`MakeVisitor`] implementation.
#[derive(Debug)]
pub struct TruncatedVisitor<V> {
    inner: V,
    max_len: usize,
}

/// A small `fmt::Write` that counts UTF-8 characters up to a limit.
struct CharCounter {
    count: usize,
    limit: usize,
}

impl CharCounter {
    fn new(limit: usize) -> Self {
        Self { count: 0, limit }
    }

    fn is_within_limit(&self) -> bool {
        self.count <= self.limit
    }
}

impl fmt::Write for CharCounter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        // Fast path: if already over the limit, stop counting.
        if self.count > self.limit {
            return Ok(());
        }
        for _ in s.chars() {
            self.count += 1;
            if self.count > self.limit {
                // Keep counting state as over-limit; no need to error.
                break;
            }
        }
        Ok(())
    }
}

impl<V> TruncatedVisitor<V> {
    fn truncate_str<'a>(&self, value: &'a str, buf: &'a mut String) -> &'a str {
        if value.chars().count() <= self.max_len {
            return value;
        }
        buf.clear();
        for ch in value.chars().take(self.max_len) {
            buf.push(ch);
        }
        buf.push_str("...");
        buf.as_str()
    }

    fn debug_within_limit(&self, value: &dyn fmt::Debug) -> bool {
        let mut counter = CharCounter::new(self.max_len);
        // Formatting into the counter cannot fail.
        let _ = write!(&mut counter, "{:?}", value);
        counter.is_within_limit()
    }

    fn truncate_debug(&self, value: &dyn fmt::Debug) -> TruncatedValue {
        // Format the value into a string so we can truncate it.
        let mut formatted = String::new();
        // Writing to a String cannot fail.
        let _ = write!(&mut formatted, "{:?}", value);
        let mut truncated = String::new();
        for ch in formatted.chars().take(self.max_len) {
            truncated.push(ch);
        }
        truncated.push_str("...");
        TruncatedValue(truncated)
    }
}

/// A pre-formatted truncated field value.
///
/// This implements [`fmt::Debug`] by emitting the already-formatted
/// representation verbatim, so that an inner visitor's `{:?}` formatting does
/// not add an extra layer of quoting.
struct TruncatedValue(String);

impl fmt::Debug for TruncatedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The value has already been formatted with `{:?}` (or is the raw
        // truncated debug output). Write it verbatim.
        f.write_str(&self.0)
    }
}

impl<V> Visit for TruncatedVisitor<V>
where
    V: Visit,
{
    #[inline]
    fn record_f64(&mut self, field: &Field, value: f64) {
        if self.debug_within_limit(&value) {
            self.inner.record_f64(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    #[inline]
    fn record_i64(&mut self, field: &Field, value: i64) {
        if self.debug_within_limit(&value) {
            self.inner.record_i64(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    #[inline]
    fn record_u64(&mut self, field: &Field, value: u64) {
        if self.debug_within_limit(&value) {
            self.inner.record_u64(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    #[inline]
    fn record_i128(&mut self, field: &Field, value: i128) {
        if self.debug_within_limit(&value) {
            self.inner.record_i128(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    #[inline]
    fn record_u128(&mut self, field: &Field, value: u128) {
        if self.debug_within_limit(&value) {
            self.inner.record_u128(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    #[inline]
    fn record_bool(&mut self, field: &Field, value: bool) {
        if self.debug_within_limit(&value) {
            self.inner.record_bool(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if value.chars().count() <= self.max_len {
            self.inner.record_str(field, value);
        } else {
            let mut buf = String::new();
            let truncated = self.truncate_str(value, &mut buf);
            // truncated borrows buf; we need to pass it as &str.
            self.inner.record_str(field, truncated);
        }
    }

    fn record_bytes(&mut self, field: &Field, value: &[u8]) {
        if self.debug_within_limit(&value) {
            self.inner.record_bytes(field, value);
        } else {
            let v = self.truncate_debug(&value);
            self.inner.record_debug(field, &v);
        }
    }

    #[cfg(feature = "std")]
    fn record_error(&mut self, field: &Field, value: &(dyn std::error::Error + 'static)) {
        // Format the error using its Display impl (as DefaultVisitor does)
        // so truncation applies to the error message.
        let mut formatted = String::new();
        let _ = write!(&mut formatted, "{}", value);
        if formatted.chars().count() <= self.max_len {
            self.inner.record_error(field, value);
        } else {
            let mut truncated = String::new();
            for ch in formatted.chars().take(self.max_len) {
                truncated.push(ch);
            }
            truncated.push_str("...");
            // Record as a debug string value. This loses the error source chain
            // formatting, but preserves the truncated message.
            self.inner.record_debug(field, &TruncatedDisplay(truncated));
        }
    }

    #[inline]
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if self.debug_within_limit(value) {
            // Pass through the original value so inner visitors that care
            // about the concrete Debug type (or formatting flags) still work
            // for non-truncated values.
            self.inner.record_debug(field, value);
        } else {
            let v = self.truncate_debug(value);
            self.inner.record_debug(field, &v);
        }
    }
}

/// A pre-formatted display/debug value used for truncated error messages.
#[cfg(feature = "std")]
struct TruncatedDisplay(String);

#[cfg(feature = "std")]
impl fmt::Debug for TruncatedDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Emit as a debug string so the output is quoted consistently.
        fmt::Debug::fmt(self.0.as_str(), f)
    }
}

impl<V, O> VisitOutput<O> for TruncatedVisitor<V>
where
    V: VisitOutput<O>,
{
    #[inline]
    fn finish(self) -> O {
        self.inner.finish()
    }
}

feature! {
    #![feature = "std"]
    use super::VisitWrite;
    use std::io;

    impl<V> VisitWrite for TruncatedVisitor<V>
    where
        V: VisitWrite,
    {
        #[inline]
        fn writer(&mut self) -> &mut dyn io::Write {
            self.inner.writer()
        }
    }
}

impl<V> VisitFmt for TruncatedVisitor<V>
where
    V: VisitFmt,
{
    #[inline]
    fn writer(&mut self) -> &mut dyn fmt::Write {
        self.inner.writer()
    }
}

#[cfg(test)]
#[cfg(all(test, feature = "alloc"))]
mod test {
    use super::*;
    use crate::field::test_util::*;
    use crate::field::MakeExt;

    #[test]
    fn truncates_long_string_value() {
        let make = MakeDebug.truncated(10);

        TestAttrs1::with(|attrs| {
            let mut s = String::new();
            {
                let mut v = make.make_visitor(&mut s);
                attrs.record(&mut v);
            }
            // "life, the universe, and everything" is truncated to 10 chars + "..."
            assert_eq!(
                s.as_str(),
                "question=\"life, the ...\"tricky=truecan_you_do_it=true"
            );
        });
    }

    #[test]
    fn does_not_truncate_short_values() {
        let make = MakeDebug.truncated(100);

        TestAttrs1::with(|attrs| {
            let mut s = String::new();
            {
                let mut v = make.make_visitor(&mut s);
                attrs.record(&mut v);
            }
            assert_eq!(
                s.as_str(),
                "question=\"life, the universe, and everything\"tricky=truecan_you_do_it=true"
            );
        });
    }

    #[test]
    fn truncates_debug_values() {
        // None is 4 chars, 42 is 2 chars, true/false fit: with limit 3,
        // "None" becomes "Non...", "true" becomes "tru...", "false" becomes "fal...".
        let make = MakeDebug.truncated(3);

        TestAttrs2::with(|attrs| {
            let mut s = String::new();
            {
                let mut v = make.make_visitor(&mut s);
                attrs.record(&mut v);
            }
            assert_eq!(
                s.as_str(),
                "question=Non...question.answer=42tricky=tru...can_you_do_it=fal..."
            );
        });
    }

}
