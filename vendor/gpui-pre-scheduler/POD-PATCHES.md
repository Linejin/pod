# Pod copy of gpui-pre-scheduler

Source: crates.io gpui-pre-scheduler 0.3.11 (Zed's `scheduler` crate,
gpui-pre snapshot of zed@f816e1f9263e3a8ef63c4baaa02e1441ce1c6038),
Apache-2.0. Registry checksum
`93c3c9f76341cdf03801699d68876915b42d5858e80c52a141ebfc350358147b`
(Cargo.lock before vendoring). Upstream LICENSE-APACHE and published package
sources retained. No global registry cache edits. Only Cargo's extraction
marker `.cargo-ok` is omitted from the published copy.

Why it is vendored: the published crate depends on `chrono` only for
`Clock::utc_now() -> DateTime<Utc>`, and `chrono` carries RUSTSEC-2026-0543.
The copy lets Pod remove `chrono` from the default dependency graph without a
`deny.toml` exception.

Modified files (Apache-2.0 4(b) notices; checked by tools/check-vendor-notices.ps1):

- `Cargo.toml`
- `src/clock.rs`

`Clock::utc_now()` returns `SystemTime` (re-exported from `web-time`, which is
`std::time::SystemTime` on native targets) instead of `chrono::DateTime<Utc>`.
`TestClock::set_utc_now` takes `SystemTime`, and the test clock still starts at
2025-07-01T23:59:58Z. `Cargo.toml.orig` stays as published.

Regression: `src/clock.rs` `pod_clock_tests` checks the start time,
`advance` and `set_utc_now`. Remove this copy when the published crate no
longer depends on `chrono`.
