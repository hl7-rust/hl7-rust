//! Criterion benchmark: redacting a result message with 200 observations.
//!
//! Run with `cargo bench -p hl7-2-redact --bench redact`, and save a baseline with
//! `-- --save-baseline before`.

// RCA-EXC-5: benchmark code, like test code, may use plain operators, `unwrap` and `expect`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::integer_division,
    clippy::default_numeric_fallback,
    reason = "RCA-EXC-5: test code may use plain operators, unwrap and expect"
)]

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use hl7_2_redact::Policy;
use std::fmt::Write as _;
use std::hint::black_box;

/// A made-up result message.
fn message() -> String {
    let mut text = String::from(
        "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|1|P|2.5\r\
         PID|1||241900^^^ACME||SMITH^JOHN||19700101|M\r",
    );
    for i in 1..=200 {
        write!(
            text,
            "OBX|{i}|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|H|||F\r"
        )
        .unwrap();
    }
    text
}

fn redact(criterion: &mut Criterion) {
    let message = message();
    let policy = Policy::routing_metadata();
    let mut group = criterion.benchmark_group("redact");
    group.throughput(Throughput::Bytes(message.len().try_into().unwrap()));
    group.bench_function("200 observations", |bencher| {
        bencher.iter(|| policy.redact(black_box(&message)));
    });
    group.finish();
}

criterion_group!(benches, redact);
criterion_main!(benches);
