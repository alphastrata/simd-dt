use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use rand::seq::SliceRandom;
use rand::SeedableRng;
use simd_dt::{DateFilter, SimdLevel};
use std::fs::File;
use std::io::{BufRead, BufReader};

fn load_commit_history() -> Vec<u64> {
    let file = File::open("test_data/rust-commit-history.txt")
        .expect("Failed to open commit history file");
    let reader = BufReader::new(file);
    let mut timestamps: Vec<u64> = reader
        .lines()
        .map(|line| line.unwrap().parse::<u64>().unwrap())
        .collect();

    let mut rng = rand::rngs::StdRng::seed_from_u64(123456789);
    timestamps.shuffle(&mut rng);

    timestamps
}

fn bench_filter_range(c: &mut Criterion) {
    let timestamps = load_commit_history();
    let start = 1500000000;
    let end = 1600000000;

    let mut group = c.benchmark_group("Filter Range");

    let supported_levels = SimdLevel::supported_levels();

    for &level in &supported_levels {
        let filter = DateFilter::with_simd_level(level);
        let name = format!("{:?}", level);
        group.bench_with_input(BenchmarkId::new("u64", &name), &timestamps, |b, ts| {
            b.iter(|| filter.filter_range(black_box(ts), black_box(start), black_box(end)))
        });
    }
    group.finish();
}

fn bench_filter_greater_than(c: &mut Criterion) {
    let timestamps = load_commit_history();
    let threshold = 1598871102;

    let mut group = c.benchmark_group("Filter Greater Than");

    let supported_levels = SimdLevel::supported_levels();

    for &level in &supported_levels {
        let filter = DateFilter::with_simd_level(level);
        let name = format!("{:?}", level);
        group.bench_with_input(BenchmarkId::new("u64", &name), &timestamps, |b, ts| {
            b.iter(|| filter.filter_greater_than(black_box(ts), black_box(threshold)))
        });
    }
    group.finish();
}

fn bench_filter_less_than(c: &mut Criterion) {
    let timestamps = load_commit_history();
    let threshold = 1598871102;

    let mut group = c.benchmark_group("Filter Less Than");

    let supported_levels = SimdLevel::supported_levels();

    for &level in &supported_levels {
        let filter = DateFilter::with_simd_level(level);
        let name = format!("{:?}", level);
        group.bench_with_input(BenchmarkId::new("u64", &name), &timestamps, |b, ts| {
            b.iter(|| filter.filter_less_than(black_box(ts), black_box(threshold)))
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_filter_range,
    bench_filter_greater_than,
    bench_filter_less_than,
);
criterion_main!(benches);
