use std::arch::x86_64::*;

/// Represents the available SIMD instruction sets
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SimdLevel {
    None,
    Avx,
    Avx2,
    Avx512,
}

impl SimdLevel {
    /// Check if this SIMD level is supported on the current architecture
    pub fn is_supported(&self) -> bool {
        match self {
            SimdLevel::None => true,
            SimdLevel::Avx => is_x86_feature_detected!("avx"),
            SimdLevel::Avx2 => is_x86_feature_detected!("avx2"),
            SimdLevel::Avx512 => is_x86_feature_detected!("avx512f"),
        }
    }

    /// Get all supported SIMD levels on the current architecture
    pub fn supported_levels() -> Vec<SimdLevel> {
        vec![
            SimdLevel::None,
            SimdLevel::Avx,
            SimdLevel::Avx2,
            SimdLevel::Avx512,
        ]
        .into_iter()
        .filter(|level| level.is_supported())
        .collect()
    }
}

/// Runtime detection of available SIMD features
pub fn detect_simd_level() -> SimdLevel {
    if is_x86_feature_detected!("avx512f") {
        SimdLevel::Avx512
    } else if is_x86_feature_detected!("avx2") {
        SimdLevel::Avx2
    } else if is_x86_feature_detected!("avx") {
        SimdLevel::Avx
    } else {
        SimdLevel::None
    }
}

/// Main date filter struct that automatically selects the best SIMD level
pub struct DateFilter {
    simd_level: SimdLevel,
}

impl DateFilter {
    /// Create a new DateFilter with automatic SIMD detection
    pub fn new() -> Self {
        Self {
            simd_level: detect_simd_level(),
        }
    }

    /// Create a DateFilter with a specific SIMD level (useful for testing)
    pub fn with_simd_level(simd_level: SimdLevel) -> Self {
        Self { simd_level }
    }

    /// Get the current SIMD level being used
    pub fn simd_level(&self) -> SimdLevel {
        self.simd_level
    }

    /// Filter timestamps that fall within the given range [start, end] (inclusive)
    pub fn filter_range(&self, timestamps: &[u64], start: u64, end: u64) -> Vec<usize> {
        // Fall back to scalar if SIMD level is not supported
        if !self.simd_level.is_supported() {
            return self.filter_range_scalar(timestamps, start, end);
        }

        unsafe {
            match self.simd_level {
                SimdLevel::Avx512 => self.filter_range_avx512(timestamps, start, end),
                SimdLevel::Avx2 => self.filter_range_avx2(timestamps, start, end),
                SimdLevel::Avx => self.filter_range_avx(timestamps, start, end),
                SimdLevel::None => self.filter_range_scalar(timestamps, start, end),
            }
        }
    }

    // AVX512 implementations (8 u64s at a time)
    #[target_feature(enable = "avx512f")]
    unsafe fn filter_range_avx512(&self, timestamps: &[u64], start: u64, end: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 8);

        let start_vec = _mm512_set1_epi64(start as i64);
        let end_vec = _mm512_set1_epi64(end as i64);

        // Process 8 u64s at a time
        for i in (0..simd_len).step_by(8) {
            let data = unsafe { _mm512_loadu_epi64(timestamps.as_ptr().add(i) as *const i64) };
            let ge_start = _mm512_cmpge_epu64_mask(data, start_vec);
            let le_end = _mm512_cmple_epu64_mask(data, end_vec);
            let mask = ge_start & le_end;

            for j in 0..8 {
                if (mask & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        // Handle remaining elements
        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts >= start && ts <= end {
                result.push(i);
            }
        }

        result
    }
    // AVX implementations (4 u64s at a time, but using 128-bit lanes)
    #[target_feature(enable = "avx")]
    unsafe fn filter_range_avx(&self, timestamps: &[u64], start: u64, end: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 2);

        let start_vec = _mm_set1_epi64x(start as i64);
        let end_vec = _mm_set1_epi64x(end as i64);

        for i in (0..simd_len).step_by(2) {
            let data = unsafe { _mm_loadu_si128(timestamps.as_ptr().add(i) as *const __m128i) };
            let ge_start = _mm_cmpgt_epi64(data, _mm_sub_epi64(start_vec, _mm_set1_epi64x(1)));
            let le_end = _mm_cmpgt_epi64(_mm_add_epi64(end_vec, _mm_set1_epi64x(1)), data);
            let mask = _mm_and_si128(ge_start, le_end);

            let mask_bits = _mm_movemask_pd(_mm_castsi128_pd(mask));

            for j in 0..2 {
                if (mask_bits & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts >= start && ts <= end {
                result.push(i);
            }
        }

        result
    }
    // Scalar fallback implementations
    fn filter_range_scalar(&self, timestamps: &[u64], start: u64, end: u64) -> Vec<usize> {
        timestamps
            .iter()
            .enumerate()
            .filter_map(|(i, &ts)| {
                if ts >= start && ts <= end {
                    Some(i)
                } else {
                    None
                }
            })
            .collect()
    }

    #[target_feature(enable = "avx512f")]
    unsafe fn filter_less_than_avx512(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 8);

        let threshold_vec = _mm512_set1_epi64(threshold as i64);

        for i in (0..simd_len).step_by(8) {
            let data = unsafe { _mm512_loadu_epi64(timestamps.as_ptr().add(i) as *const i64) };
            let mask = _mm512_cmplt_epu64_mask(data, threshold_vec);

            for j in 0..8 {
                if (mask & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts < threshold {
                result.push(i);
            }
        }

        result
    }
    /// Filter timestamps that are less than the given threshold
    pub fn filter_less_than(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        if !self.simd_level.is_supported() {
            return self.filter_less_than_scalar(timestamps, threshold);
        }

        unsafe {
            match self.simd_level {
                SimdLevel::Avx512 => self.filter_less_than_avx512(timestamps, threshold),
                SimdLevel::Avx2 => self.filter_less_than_avx2(timestamps, threshold),
                SimdLevel::Avx => self.filter_less_than_avx(timestamps, threshold),
                SimdLevel::None => self.filter_less_than_scalar(timestamps, threshold),
            }
        }
    }
    #[target_feature(enable = "avx")]
    unsafe fn filter_less_than_avx(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 2);

        let threshold_vec = _mm_set1_epi64x(threshold as i64);

        for i in (0..simd_len).step_by(2) {
            let data = unsafe { _mm_loadu_si128(timestamps.as_ptr().add(i) as *const __m128i) };
            let mask = _mm_cmpgt_epi64(threshold_vec, data);
            let mask_bits = _mm_movemask_pd(_mm_castsi128_pd(mask));

            for j in 0..2 {
                if (mask_bits & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts < threshold {
                result.push(i);
            }
        }

        result
    }
    // AVX2 implementations (4 u64s at a time)
    #[target_feature(enable = "avx2")]
    unsafe fn filter_range_avx2(&self, timestamps: &[u64], start: u64, end: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 4);

        let start_vec = _mm256_set1_epi64x(start as i64);
        let end_vec = _mm256_set1_epi64x(end as i64);

        for i in (0..simd_len).step_by(4) {
            let data = unsafe { _mm256_loadu_si256(timestamps.as_ptr().add(i) as *const __m256i) };
            let ge_start =
                _mm256_cmpgt_epi64(data, _mm256_sub_epi64(start_vec, _mm256_set1_epi64x(1)));
            let le_end = _mm256_cmpgt_epi64(_mm256_add_epi64(end_vec, _mm256_set1_epi64x(1)), data);
            let mask = _mm256_and_si256(ge_start, le_end);

            let mask_bits = _mm256_movemask_pd(_mm256_castsi256_pd(mask));

            for j in 0..4 {
                if (mask_bits & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts >= start && ts <= end {
                result.push(i);
            }
        }

        result
    }
    fn filter_less_than_scalar(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        timestamps
            .iter()
            .enumerate()
            .filter_map(|(i, &ts)| if ts < threshold { Some(i) } else { None })
            .collect()
    }
    #[target_feature(enable = "avx2")]
    unsafe fn filter_less_than_avx2(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 4);

        let threshold_vec = _mm256_set1_epi64x(threshold as i64);

        for i in (0..simd_len).step_by(4) {
            let data = unsafe { _mm256_loadu_si256(timestamps.as_ptr().add(i) as *const __m256i) };
            let mask = _mm256_cmpgt_epi64(threshold_vec, data);
            let mask_bits = _mm256_movemask_pd(_mm256_castsi256_pd(mask));

            for j in 0..4 {
                if (mask_bits & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts < threshold {
                result.push(i);
            }
        }

        result
    }

    /// Filter timestamps that are greater than the given threshold
    pub fn filter_greater_than(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        if !self.simd_level.is_supported() {
            return self.filter_greater_than_scalar(timestamps, threshold);
        }

        unsafe {
            match self.simd_level {
                SimdLevel::Avx512 => self.filter_greater_than_avx512(timestamps, threshold),
                SimdLevel::Avx2 => self.filter_greater_than_avx2(timestamps, threshold),
                SimdLevel::Avx => self.filter_greater_than_avx(timestamps, threshold),
                SimdLevel::None => self.filter_greater_than_scalar(timestamps, threshold),
            }
        }
    }
    #[target_feature(enable = "avx512f")]
    unsafe fn filter_greater_than_avx512(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 8);

        let threshold_vec = _mm512_set1_epi64(threshold as i64);

        for i in (0..simd_len).step_by(8) {
            let data = unsafe { _mm512_loadu_epi64(timestamps.as_ptr().add(i) as *const i64) };
            let mask = _mm512_cmpgt_epu64_mask(data, threshold_vec);

            for j in 0..8 {
                if (mask & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        // Handle remaining elements
        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts > threshold {
                result.push(i);
            }
        }

        result
    }
    #[target_feature(enable = "avx2")]
    unsafe fn filter_greater_than_avx2(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 4);

        let sign_flip = _mm256_set1_epi64x(1 << 63);
        let threshold_vec = _mm256_set1_epi64x(threshold as i64);
        let threshold_unsigned = _mm256_xor_si256(threshold_vec, sign_flip);

        for i in (0..simd_len).step_by(4) {
            let data = unsafe { _mm256_loadu_si256(timestamps.as_ptr().add(i) as *const __m256i) };
            let data_unsigned = _mm256_xor_si256(data, sign_flip);
            let mask = _mm256_cmpgt_epi64(data_unsigned, threshold_unsigned);
            let mask_bits = _mm256_movemask_pd(_mm256_castsi256_pd(mask));

            for j in 0..4 {
                if (mask_bits & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        // Handle remaining elements
        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts > threshold {
                result.push(i);
            }
        }

        result
    }
    #[target_feature(enable = "avx")]
    unsafe fn filter_greater_than_avx(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        let mut result = Vec::new();
        let len = timestamps.len();
        let simd_len = len - (len % 2);

        let sign_flip = _mm_set1_epi64x(1 << 63);
        let threshold_vec = _mm_set1_epi64x(threshold as i64);
        let threshold_unsigned = _mm_xor_si128(threshold_vec, sign_flip);

        for i in (0..simd_len).step_by(2) {
            let data = unsafe { _mm_loadu_si128(timestamps.as_ptr().add(i) as *const __m128i) };
            let data_unsigned = _mm_xor_si128(data, sign_flip);
            let mask = _mm_cmpgt_epi64(data_unsigned, threshold_unsigned);
            let mask_bits = _mm_movemask_pd(_mm_castsi128_pd(mask));

            for j in 0..2 {
                if (mask_bits & (1 << j)) != 0 {
                    result.push(i + j);
                }
            }
        }

        // Handle remaining elements
        for (i, &ts) in timestamps[simd_len..len].iter().enumerate() {
            if ts > threshold {
                result.push(i);
            }
        }

        result
    }
    fn filter_greater_than_scalar(&self, timestamps: &[u64], threshold: u64) -> Vec<usize> {
        timestamps
            .iter()
            .enumerate()
            .filter_map(|(i, &ts)| if ts > threshold { Some(i) } else { None })
            .collect()
    }
}

impl Default for DateFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "chrono")]
impl DateFilter {
    /// Filter timestamps that fall within the given range [start, end] (inclusive)
    pub fn filter_range_chrono<Tz: chrono::TimeZone>(
        &self,
        timestamps: &[chrono::DateTime<Tz>],
        start: chrono::DateTime<Tz>,
        end: chrono::DateTime<Tz>,
    ) -> Vec<usize> {
        let u64_timestamps: Vec<u64> = timestamps.iter().map(|dt| dt.timestamp() as u64).collect();
        let start_u64 = start.timestamp() as u64;
        let end_u64 = end.timestamp() as u64;
        self.filter_range(&u64_timestamps, start_u64, end_u64)
    }

    /// Filter timestamps that are greater than the given threshold
    pub fn filter_greater_than_chrono<Tz: chrono::TimeZone>(
        &self,
        timestamps: &[chrono::DateTime<Tz>],
        threshold: chrono::DateTime<Tz>,
    ) -> Vec<usize> {
        let u64_timestamps: Vec<u64> = timestamps.iter().map(|dt| dt.timestamp() as u64).collect();
        let threshold_u64 = threshold.timestamp() as u64;
        self.filter_greater_than(&u64_timestamps, threshold_u64)
    }

    /// Filter timestamps that are less than the given threshold
    pub fn filter_less_than_chrono<Tz: chrono::TimeZone>(
        &self,
        timestamps: &[chrono::DateTime<Tz>],
        threshold: chrono::DateTime<Tz>,
    ) -> Vec<usize> {
        let u64_timestamps: Vec<u64> = timestamps.iter().map(|dt| dt.timestamp() as u64).collect();
        let threshold_u64 = threshold.timestamp() as u64;
        self.filter_less_than(&u64_timestamps, threshold_u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_test_timestamps() -> Vec<u64> {
        vec![
            1000, 1500, 2000, 2500, 3000, 3500, 4000, 4500, 5000, 5500, 6000, 6500, 7000, 7500,
            8000, 8500, 9000, 9500, 10000, 10500,
        ]
    }

    #[test]
    fn test_simd_detection() {
        let level = detect_simd_level();
        println!("Detected SIMD level: {:?}", level);
        assert!(matches!(
            level,
            SimdLevel::None | SimdLevel::Avx | SimdLevel::Avx2 | SimdLevel::Avx512
        ));
    }

    #[test]
    fn test_simd_level_support() {
        let supported = SimdLevel::supported_levels();
        println!("Supported SIMD levels: {:?}", supported);

        // None should always be supported
        assert!(SimdLevel::None.is_supported());
        assert!(supported.contains(&SimdLevel::None));

        // Test each level individually
        for level in [
            SimdLevel::None,
            SimdLevel::Avx,
            SimdLevel::Avx2,
            SimdLevel::Avx512,
        ] {
            if level.is_supported() {
                assert!(supported.contains(&level));
            }
        }
    }

    #[test]
    fn test_filter_range_scalar() {
        let filter = DateFilter::with_simd_level(SimdLevel::None);
        let timestamps = generate_test_timestamps();
        let result = filter.filter_range(&timestamps, 2000, 6000);
        let expected: Vec<usize> = vec![2, 3, 4, 5, 6, 7, 8, 9, 10];
        assert_eq!(result, expected);
    }

    #[test]
    fn test_filter_greater_than_scalar() {
        let filter = DateFilter::with_simd_level(SimdLevel::None);
        let timestamps = generate_test_timestamps();
        let result = filter.filter_greater_than(&timestamps, 5000);
        let expected: Vec<usize> = vec![9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19];
        assert_eq!(result, expected);
    }

    #[test]
    fn test_filter_less_than_scalar() {
        let filter = DateFilter::with_simd_level(SimdLevel::None);
        let timestamps = generate_test_timestamps();
        let result = filter.filter_less_than(&timestamps, 5000);
        let expected: Vec<usize> = vec![0, 1, 2, 3, 4, 5, 6, 7];
        assert_eq!(result, expected);
    }

    #[test]
    fn test_consistency_across_simd_levels() {
        let timestamps = generate_test_timestamps();
        let start = 2500;
        let end = 7500;

        let scalar_filter = DateFilter::with_simd_level(SimdLevel::None);
        let scalar_result = scalar_filter.filter_range(&timestamps, start, end);

        // Test only supported SIMD levels
        let supported_levels = SimdLevel::supported_levels();
        for &level in &supported_levels {
            if level == SimdLevel::None {
                continue; // Skip scalar, already tested
            }

            let simd_filter = DateFilter::with_simd_level(level);
            let simd_result = simd_filter.filter_range(&timestamps, start, end);
            assert_eq!(
                scalar_result, simd_result,
                "SIMD level {:?} produced different results",
                level
            );
        }
    }

    #[test]
    fn test_unsupported_simd_fallback() {
        let timestamps = generate_test_timestamps();

        // Test that unsupported SIMD levels fall back to scalar
        for level in [SimdLevel::Avx, SimdLevel::Avx2, SimdLevel::Avx512] {
            if !level.is_supported() {
                let filter = DateFilter::with_simd_level(level);
                let result = filter.filter_range(&timestamps, 2000, 6000);

                // Should produce same result as scalar
                let scalar_filter = DateFilter::with_simd_level(SimdLevel::None);
                let scalar_result = scalar_filter.filter_range(&timestamps, 2000, 6000);

                assert_eq!(
                    result, scalar_result,
                    "Unsupported SIMD level {:?} didn't fall back to scalar correctly",
                    level
                );
            }
        }
    }

    #[test]
    fn test_empty_input() {
        let filter = DateFilter::new();
        let timestamps: Vec<u64> = vec![];
        let result = filter.filter_range(&timestamps, 1000, 2000);
        assert_eq!(result, vec![]);
    }

    #[test]
    fn test_single_element() {
        let filter = DateFilter::new();
        let timestamps = vec![1500];
        let result = filter.filter_range(&timestamps, 1000, 2000);
        assert_eq!(result, vec![0]);

        let result = filter.filter_range(&timestamps, 2000, 3000);
        assert_eq!(result, vec![]);
    }

    #[test]
    fn test_large_dataset() {
        let filter = DateFilter::new();
        let timestamps: Vec<u64> = (0..10000).map(|i| i as u64 * 100).collect();
        let result = filter.filter_range(&timestamps, 250000, 750000);
        let expected: Vec<usize> = (2500..=7500).collect();
        assert_eq!(result, expected);
    }

    #[test]
    fn test_edge_cases() {
        let filter = DateFilter::new();
        let timestamps = vec![u64::MIN, 1000, u64::MAX];

        // Test range that includes MIN
        let result = filter.filter_range(&timestamps, u64::MIN, 1000);
        assert_eq!(result, vec![0, 1]);

        // Test range that includes MAX
        let result = filter.filter_range(&timestamps, 1000, u64::MAX);
        assert_eq!(result, vec![1, 2]);
    }
}

#[cfg(all(test, feature = "chrono"))]
mod chrono_tests {
    use super::*;
    use chrono::{DateTime, TimeZone, Utc};

    fn generate_chrono_timestamps() -> Vec<DateTime<Utc>> {
        vec![
            Utc.with_ymd_and_hms(2023, 1, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 2, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 3, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 4, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 5, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 6, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 7, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 8, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 9, 1, 0, 0, 0).unwrap(),
            Utc.with_ymd_and_hms(2023, 10, 1, 0, 0, 0).unwrap(),
        ]
    }

    #[test]
    fn test_chrono_filter_range() {
        let chrono_timestamps = generate_chrono_timestamps();

        let start = Utc.with_ymd_and_hms(2023, 3, 15, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2023, 8, 15, 0, 0, 0).unwrap();

        let filter = DateFilter::new();
        let simd_result = filter.filter_range_chrono(&chrono_timestamps, start, end);

        let scalar_result: Vec<usize> = chrono_timestamps
            .iter()
            .enumerate()
            .filter_map(|(i, &ts)| {
                if ts >= start && ts <= end {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();

        assert_eq!(simd_result, scalar_result);
    }

    #[test]
    fn test_chrono_filter_greater_than() {
        let chrono_timestamps = generate_chrono_timestamps();

        let threshold = Utc.with_ymd_and_hms(2023, 6, 15, 0, 0, 0).unwrap();

        let filter = DateFilter::new();
        let simd_result = filter.filter_greater_than_chrono(&chrono_timestamps, threshold);

        let scalar_result: Vec<usize> = chrono_timestamps
            .iter()
            .enumerate()
            .filter_map(|(i, &ts)| if ts > threshold { Some(i) } else { None })
            .collect();

        assert_eq!(simd_result, scalar_result);
    }

    #[test]
    fn test_chrono_filter_less_than() {
        let chrono_timestamps = generate_chrono_timestamps();

        let threshold = Utc.with_ymd_and_hms(2023, 7, 15, 0, 0, 0).unwrap();

        let filter = DateFilter::new();
        let simd_result = filter.filter_less_than_chrono(&chrono_timestamps, threshold);

        let scalar_result: Vec<usize> = chrono_timestamps
            .iter()
            .enumerate()
            .filter_map(|(i, &ts)| if ts < threshold { Some(i) } else { None })
            .collect();

        assert_eq!(simd_result, scalar_result);
    }
}
