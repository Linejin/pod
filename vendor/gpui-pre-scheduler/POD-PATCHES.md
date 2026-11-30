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

None yet: this commit is the unmodified published package.
