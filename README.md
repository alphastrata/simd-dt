# SIMD-accelerated Date/Timestamp Filtering

`simd-dt` is basically hard-coded implementations of some SIMD enabled filtering ops with runtime detection for (AVX, AVX2, AVX512), with vanilla fallbacks.

As timestamps are _usually_ some kinda `u64`s they're perfect for playing around with SIMD, as you can fit 4-8-16 etc of them into a given SIMD register at any one time.

## Features

- **Range filtering**: Find all timestamps between a start and end date.
- **Greater-than filtering**: Find all timestamps after a given date.
- **Less-than filtering**: Find all timestamps before a given date.
- **Performance**: See significant speedups over traditional scalar filtering, especially for large datasets.
- **Effortless** casting between `chrono` types (as they all implement something akin to `.timestamp() -> u64`)

## Usage

First, add `simd-dt` to your `Cargo.toml`:

```toml
[dependencies]
simd-dt = "0.1.0" # Replace with the actual version
```

Then, use the `DateFilter` to perform filtering operations:

```rust
use simd_dt::{DateFilter, SimdLevel};

fn main() {
    // Create a new DateFilter. It will automatically detect the best SIMD level.
    let filter = DateFilter::new();
    println!("Using SIMD level: {:?}", filter.simd_level());

    let timestamps: Vec<u64> = vec![
        1672531200, // 2023-01-01 00:00:00
        1675209600, // 2023-02-01 00:00:00
        1677628800, // 2023-03-01 00:00:00
        1680307200, // 2023-04-01 00:00:00
        1682899200, // 2023-05-01 00:00:00
    ];

    let start_date = 1675209600; // 2023-02-01
    let end_date = 1680307200;   // 2023-04-01

    // Find timestamps between February and April 2023.
    // The result is a Vec<usize> of indices of the matching timestamps.
    let indices = filter.filter_range(&timestamps, start_date, end_date);

    assert_eq!(indices, vec![1, 2, 3]);

    println!("Found matching timestamps at indices: {:?}", indices);
}
```

## Tests

> This library uses the `unsafe` keyword, don't let that frighten you **all** SIMD code does.

```sh
cargo test
```

or, with `chrono` features

```sh
cargo test -F chrono
```

# Performance

It is not uncommon for the `rustc+llvm` to have your back and just use SIMD ops on vanilla code you write with Rust, especially with `rustc` and the compiler team being as awesome as they are.
But, sometimes the optimisations don't happen (for reasons unknown to me) -- which is why I wrote this library, to 'grab the bull by the horns' so to speak.

Benchmarks run on a dataset made up of the commit history timestmaps from the rust-project itself, at the time of writing this read me there's ~304,000 of them.

```sh
❯ dust test_data/
3.2M   ┌── rust-commit-history.txt

❯ wc -l test_data/rust-commit-history.txt 
304037 
```

On a relatively new AMD laptop CPU (quite system, but, on battery), AMD Ryzen 7 7840U, note that the benchmark randomises the ordering of the timestamps from the raw data after reading them.

The timestamps in the `benches/filter_bench.rs` are set to be (as close is as practical) to the median timestamp, so for all `>` or `<` ops ~50% of the data is either side, this is in an attempt to elliminate the branch-predictor's potential effects on results.

## Results:

`1.2 ~ 1.5x` vs scalar.

Here's the benchmark data as a markdown table:

| Benchmark | Type | Implementation | Time (Low) | Time (Avg) | Time (High) |
|-----------|------|----------------|------------|------------|-------------|
| Filter Range | u64 | None | 1.0341 ms | 1.0342 ms | 1.0344 ms |
| | u64 | Avx | 820.13 µs | 820.49 µs | 820.87 µs |
| | u64 | Avx2 | 707.26 µs | 707.73 µs | 708.35 µs |
| | u64 | Avx512 | 671.45 µs | 671.60 µs | 671.75 µs |
| Filter Greater Than | u64 | None | 925.80 µs | 926.35 µs | 926.85 µs |
| | u64 | Avx | 1.2026 ms | 1.2028 ms | 1.2030 ms |
| | u64 | Avx2 | 1.0227 ms | 1.0229 ms | 1.0231 ms |
| | u64 | Avx512 | 898.25 µs | 898.63 µs | 899.23 µs |
| Filter Less Than | u64 | None | 945.96 µs | 947.22 µs | 949.03 µs |
| | u64 | Avx | 1.1622 ms | 1.1624 ms | 1.1626 ms |
| | u64 | Avx2 | 991.09 µs | 991.30 µs | 991.52 µs |
| | u64 | Avx512 | 884.42 µs | 884.54 µs | 884.66 µs |

> CPU: AMD Ryzen 7 7840U w/ Radeon 780M Graphics (16) @ 5.13, Kernel: 6.12.10-76061203-generic

______________________________________________________________________

### Reproducing:

0. clone this repo && go there
1. get data
1. run benches
1. look at prettyful graphs

```sh
sudo chmod +x ./scripts/get_rust_commits.sh
./scripts/get_rust_commits.sh
rm -rf ./rust-repo # or you can just leave it there... but I wouldn't it's a waste of valuable disk space after all.

cargo bench -F chrono
firefox ./target/criterion/index.html
```
