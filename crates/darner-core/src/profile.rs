//! Opt-in Tracy profiling zones and frame marks (`profile-tracy` feature).
//!
//! When built without `profile-tracy`, every entry point and [`crate::profile_span!`]
//! compiles to a zero-cost no-op. When built with `profile-tracy`, the client uses
//! `manual-lifetime` + `ondemand` so tests and short CLI invocations never spawn
//! background network threads until [`start`] is called.

#[cfg(feature = "profile-tracy")]
use std::sync::OnceLock;

/// Guard for an active profiling zone; ends the zone on drop.
#[must_use = "profiling spans end immediately unless bound to a local (e.g. `let _span = ...`)"]
pub struct SpanGuard {
    #[cfg(feature = "profile-tracy")]
    _span: Option<tracy_client::Span>,
    #[cfg(not(feature = "profile-tracy"))]
    _span: (),
}

impl SpanGuard {
    /// Explicitly ends the span early.
    #[inline(always)]
    pub fn end(self) {}

    #[doc(hidden)]
    #[cfg(feature = "profile-tracy")]
    #[inline(always)]
    pub fn from_tracy(span: Option<tracy_client::Span>) -> Self {
        Self { _span: span }
    }

    #[doc(hidden)]
    #[cfg(not(feature = "profile-tracy"))]
    #[inline(always)]
    pub const fn noop() -> Self {
        Self { _span: () }
    }
}

/// Starts the Tracy client once for this process. Idempotent; no-op without
/// the `profile-tracy` feature.
pub fn start() {
    #[cfg(feature = "profile-tracy")]
    {
        static CLIENT: OnceLock<tracy_client::Client> = OnceLock::new();
        let _ = CLIENT.get_or_init(tracy_client::Client::start);
    }
}

/// Whether the Tracy client is currently active in this process.
#[inline(always)]
pub fn is_running() -> bool {
    #[cfg(feature = "profile-tracy")]
    {
        tracy_client::Client::is_running()
    }
    #[cfg(not(feature = "profile-tracy"))]
    {
        false
    }
}

/// Marks the end of a presented frame in Tracy. Safe no-op if [`start`] was
/// not called or `profile-tracy` is disabled.
#[inline(always)]
pub fn frame_mark() {
    #[cfg(feature = "profile-tracy")]
    if let Some(client) = tracy_client::Client::running() {
        client.frame_mark();
    }
}

/// Starts a scoped profiling span that ends when the returned [`crate::profile::SpanGuard`]
/// is dropped.
///
/// * `profile_span!()` and `profile_span!("literal")` use a static
///   `SpanLocation` at the call site.
/// * Never panics if [`crate::profile::start`] has not been called, and compiles
///   to a zero-cost no-op when the `profile-tracy` feature is disabled.
#[macro_export]
#[cfg(feature = "profile-tracy")]
macro_rules! profile_span {
    () => {{
        let loc = $crate::__tracy_client::span_location!();
        $crate::profile::SpanGuard::from_tracy(
            $crate::__tracy_client::Client::running().map(|c| c.span(loc, 0)),
        )
    }};
    ($name:literal) => {{
        let loc = $crate::__tracy_client::span_location!($name);
        $crate::profile::SpanGuard::from_tracy(
            $crate::__tracy_client::Client::running().map(|c| c.span(loc, 0)),
        )
    }};
}

/// Starts a scoped profiling span (zero-cost no-op without `profile-tracy`).
#[macro_export]
#[cfg(not(feature = "profile-tracy"))]
macro_rules! profile_span {
    () => {
        $crate::profile::SpanGuard::noop()
    };
    ($name:literal) => {
        $crate::profile::SpanGuard::noop()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_and_frame_marks_work_before_and_after_start() {
        // Before `start()`: never panics and does not require a running client.
        assert!(!is_running());
        {
            let _a = crate::profile_span!();
            let _b = crate::profile_span!("darner_core::test_before_start");
            frame_mark();
        }

        // Calling `start()` is idempotent.
        start();
        start();
        assert_eq!(is_running(), cfg!(feature = "profile-tracy"));

        {
            let _a = crate::profile_span!();
            let b = crate::profile_span!("darner_core::test_after_start");
            b.end();
            frame_mark();
        }
    }
}
