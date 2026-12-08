# Implementation Plan: Rust Optimization Phase 1 – Image Processing & Math Engine

## Overview

Phase 1 delivers two optimized Rust modules to replace C++ implementations:
- **Image Processing Engine**: Gaussian blur, 12-param color adjustments, noise & vignette effects
- **Geometric Math Engine**: 3D transformations, hit detection, matrix operations

Both modules use Rayon for parallelization and nalgebra for SIMD math, targeting 20-50% performance improvement while maintaining 100% backward compatibility with existing Kotlin code.

---

## Tasks

### 1. Project Setup & Build Configuration

- [ ] 1.1 Initialize Rust project structure
  - Create `app/src/main/cpp/rust/` directory
  - Init Cargo project: `cargo init --lib`
  - _Requirements: R4.1_

- [ ] 1.2 Configure Cargo.toml with dependencies
  - Add `jni`, `rayon`, `nalgebra`, `ndarray` crates
  - Add dev-dependencies: `proptest`, `criterion`
  - Configure profile.release (opt-level=3, lto=fat)
  - _Requirements: R4.1, R4.2_

- [ ] 1.3 Create Rust module structure
  - Create `src/image_processing/mod.rs`
  - Create `src/geometric_math/mod.rs`
  - Create `src/jni_bindings.rs`
  - Create `src/error.rs`
  - Export all modules in `src/lib.rs`
  - _Requirements: R4.3_

- [ ] 1.4 Integrate with CMakeLists.txt
  - Add cargo build command to CMake
  - Link Rust static library into flyerpix_engine
  - Verify build chains: Gradle → CMake → cargo → Rust binaries
  - _Requirements: R4.1, R4.3_

- [ ] 1.5 Test build on all 4 ABIs
  - Build for arm64-v8a, armeabi-v7a, x86, x86_64
  - Verify no link errors or missing symbols
  - Measure build time (should add <30s to full build)
  - _Requirements: R4.1_

### 2. Image Processing Engine – Blur

- [ ] 2.1 Implement Gaussian kernel generation
  - Function: `fn gaussian_kernel(radius: usize, sigma: f32) -> Vec<f32>`
  - Compute kernel coefficients
  - Normalize kernel sum = 1.0
  - Unit test: 5 cases (different radii, verify normalization)
  - _Requirements: R1.1_

- [ ] 2.2 Implement vertical blur pass
  - Function: `fn blur_vertical(src: &[u32], dst: &mut [u32], width: usize, height: usize, kernel: &[f32])`
  - Apply kernel vertically per-column
  - Clamp edges (replicate boundary pixels)
  - Use Rayon to parallelize over columns
  - _Requirements: R1.1, R1.4_

- [ ] 2.3 Implement horizontal blur pass
  - Function: `fn blur_horizontal(src: &[u32], dst: &mut [u32], width: usize, height: usize, kernel: &[f32])`
  - Apply kernel horizontally per-row
  - Clamp edges
  - Use Rayon to parallelize over rows
  - _Requirements: R1.1, R1.4_

- [ ] 2.4 Create safe blur wrapper
  - Function: `pub fn blur_pixels_safe(pixels: &mut [u32], width: usize, height: usize, radius: f32) -> Result<(), ImageProcessingError>`
  - Allocate temporary buffer for 2-pass
  - Call blur_vertical, then blur_horizontal
  - Handle edge cases (1×1 image, radius=0)
  - _Requirements: R1.1, R1.5_

- [ ] 2.5 Create JNI binding for blur
  - Function: `#[no_mangle] pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_blurPixels(...)`
  - Extract pixels array from JNI
  - Call blur_pixels_safe
  - Handle errors gracefully
  - _Requirements: R2.3.1, R2.3.2_

- [ ] 2.6 Write blur unit tests
  - Test: Kernel normalization (sum = 1.0)
  - Test: Blur preserves image dimensions
  - Test: Blur output pixels in valid range [0, 255]
  - Test: Edge pixels handled correctly
  - Benchmark: 1920×1080 blur (compare vs C++ reference)
  - _Requirements: R1.1, R5.1, R5.3_

### 3. Image Processing Engine – Color Adjustments

- [ ] 3.1 Implement RGB ↔ HSV conversion
  - Function: `fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32)`
  - Function: `fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8)`
  - Handle edge cases (gray pixels, hue undefined)
  - Unit test: 10 test cases (extremes, gray, colors)
  - _Requirements: R1.2_

- [ ] 3.2 Implement color adjustment curve
  - Function: `fn apply_brightness_contrast(pixel: u32, brightness: f32, contrast: f32) -> u32`
  - Apply brightness shift + contrast scaling
  - Clamp output to [0, 255]
  - Vectorizable for Rayon
  - _Requirements: R1.2_

- [ ] 3.3 Implement saturation & hue adjustment
  - Function: `fn adjust_saturation_hue(r: u8, g: u8, b: u8, sat: f32, hue: f32) -> (u8, u8, u8)`
  - Convert RGB → HSV, adjust S and H, convert back
  - Handle neutral grays
  - _Requirements: R1.2_

- [ ] 3.4 Implement exposure, highlights, shadows
  - Function: `fn adjust_exposure_tones(pixel: u32, exposure: f32, highlights: f32, shadows: f32) -> u32`
  - Apply tone curve adjustments
  - Preserve clipping behavior
  - _Requirements: R1.2_

- [ ] 3.5 Implement temperature & tint
  - Function: `fn adjust_temperature_tint(r: u8, g: u8, b: u8, temp: f32, tint: f32) -> (u8, u8, u8)`
  - Warm/cool color shifts
  - Magnenta/green tint shifts
  - _Requirements: R1.2_

- [ ] 3.6 Implement gamma & vibrance
  - Function: `fn apply_gamma_vibrance(pixel: u32, gamma: f32, vibrance: f32) -> u32`
  - Gamma correction per channel
  - Selective saturation boost (vibrance)
  - _Requirements: R1.2_

- [ ] 3.7 Create unified color adjust wrapper
  - Function: `pub fn color_adjust_safe(pixels: &mut [u32], width: usize, height: usize, brightness: f32, contrast: f32, saturation: f32, hue: f32, exposure: f32, highlights: f32, shadows: f32, temperature: f32, tint: f32, gamma: f32, vibrance: f32) -> Result<(), ImageProcessingError>`
  - Validate all parameters in valid ranges
  - Use Rayon to parallelize per-pixel adjustments
  - _Requirements: R1.2, R1.4_

- [ ] 3.8 Create JNI binding for color adjust
  - Function: `#[no_mangle] pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyColorMatrix(...)`
  - Parse all 12 parameters
  - Call color_adjust_safe
  - _Requirements: R2.3.1_

- [ ] 3.9 Write color adjust unit tests
  - Test: Zero adjustment = identity (output = input)
  - Test: Each parameter independently (others = 0)
  - Test: Combined adjustments
  - Benchmark: 1920×1080 color adjust (all 12 params)
  - _Requirements: R1.2, R5.1, R5.2_

### 4. Image Processing Engine – Effects (Noise & Vignette)

- [ ] 4.1 Implement seeded PRNG for noise
  - Function: `struct NoiseGenerator { seed: u32, state: u32 }`
  - Implement deterministic random number generation
  - Thread-local state (each thread has own seed)
  - _Requirements: R1.3_

- [ ] 4.2 Implement noise generation
  - Function: `fn generate_noise(x: usize, y: usize, alpha: i32, generator: &mut NoiseGenerator) -> u32`
  - Generate grain pattern based on seed
  - Alpha blends noise with original pixel
  - _Requirements: R1.3_

- [ ] 4.3 Implement vignette overlay
  - Function: `fn apply_vignette(x: usize, y: usize, width: usize, height: usize, pixel: u32) -> u32`
  - Radial darkening from center to edges
  - Gaussian falloff curve
  - _Requirements: R1.3_

- [ ] 4.4 Create unified effects wrapper
  - Function: `pub fn effects_safe(pixels: &mut [u32], width: usize, height: usize, noise_alpha: i32, noise_seed: u32, vignette: bool) -> Result<(), ImageProcessingError>`
  - Apply noise and/or vignette
  - Use Rayon to parallelize per-row
  - _Requirements: R1.3, R1.4_

- [ ] 4.5 Create JNI binding for effects
  - Function: `#[no_mangle] pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyNoiseVignette(...)`
  - Parse noise & vignette parameters
  - Call effects_safe
  - _Requirements: R2.3.1_

- [ ] 4.6 Write effects unit tests
  - Test: Noise is deterministic (same seed = same pattern)
  - Test: Vignette darkens edges
  - Test: Combined noise + vignette
  - Benchmark: 1920×1080 effects
  - _Requirements: R1.3, R5.1_

### 5. Geometric Math Engine – 3D Transforms

- [ ] 5.1 Define data structures
  - Create `struct Matrix4x4 { data: [f32; 16] }` (row-major)
  - Create `struct Vector3 { x, y, z: f32 }`
  - Create `struct Point2D { x, y: f32 }`
  - Implement conversions to nalgebra types
  - _Requirements: R2.1_

- [ ] 5.2 Implement 3D point projection
  - Function: `fn transform_3d_point(point: &Vector3, matrix: &Matrix4x4) -> Point2D`
  - Convert to homogeneous coordinates [x, y, z, 1]
  - Matrix-vector multiply using nalgebra
  - Perspective divide: (x/w, y/w)
  - _Requirements: R2.1_

- [ ] 5.3 Implement batch point transforms
  - Function: `fn transform_batch(points: &[Vector3], matrix: &Matrix4x4) -> Vec<Point2D>`
  - Use Rayon to parallelize over point batches
  - Each thread processes independent points
  - _Requirements: R2.1, R1.4_

- [ ] 5.4 Create safe transform wrapper
  - Function: `pub fn transform_3d_safe(points: &[Vector3], matrix: &Matrix4x4) -> Result<Vec<Point2D>, GeometricError>`
  - Validate inputs (non-zero matrix, etc.)
  - Call nalgebra math
  - _Requirements: R2.1_

- [ ] 5.5 Create JNI binding for 3D transform
  - Function: `#[no_mangle] pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_transform3D(...)`
  - Extract JNI arrays (points, matrix)
  - Call transform_3d_safe
  - Write results back
  - _Requirements: R2.3.1_

- [ ] 5.6 Write transform unit tests
  - Test: Identity matrix = no change
  - Test: Batch vs single transforms match
  - Test: Associativity (Property 3)
  - Property test: Random matrices + points
  - Benchmark: 1000 transforms (compare vs Java Math)
  - _Requirements: R2.1, R5.1, R5.3_

### 6. Geometric Math Engine – Hit Detection

- [ ] 6.1 Implement point-in-circle test
  - Function: `fn point_in_circle(px: f32, py: f32, cx: f32, cy: f32, radius: f32) -> bool`
  - Compute squared distance (avoid sqrt)
  - Compare to radius²
  - _Requirements: R2.2_

- [ ] 6.2 Implement circle-rectangle collision
  - Function: `fn circle_rect_collide(cx: f32, cy: f32, r: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> bool`
  - Find closest point on rect to circle center
  - Compute distance to that point
  - _Requirements: R2.2_

- [ ] 6.3 Implement point-in-polygon test
  - Function: `fn point_in_polygon(px: f32, py: f32, polygon: &[Point2D]) -> bool`
  - Ray-casting algorithm
  - Handle edge cases (on boundary, etc.)
  - _Requirements: R2.2_

- [ ] 6.4 Create safe hit detection wrappers
  - Function: `pub fn hit_detect_circle_safe(...) -> Result<bool, GeometricError>`
  - Function: `pub fn hit_detect_rect_safe(...) -> Result<bool, GeometricError>`
  - Validate inputs
  - _Requirements: R2.2_

- [ ] 6.5 Create JNI bindings for hit detection
  - Function: `#[no_mangle] pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_hitDetectCircle(...)`
  - Parse coordinates
  - Call hit_detect_* functions
  - _Requirements: R2.3.1_

- [ ] 6.6 Write hit detection unit tests
  - Test: Deterministic (Property 4)
  - Test: Boundary cases (on edge, at vertex, etc.)
  - Test: Edge cases (degenerate shapes)
  - Benchmark: 1000 collision queries
  - _Requirements: R2.2, R5.1_

### 7. JNI Bindings & Error Handling

- [ ] 7.1 Define error types
  - Create `enum ImageProcessingError { InvalidDimensions, InvalidRadius, AllocError, OutOfMemory, JniError }`
  - Create `enum GeometricError { SingularMatrix, InvalidDimensions }`
  - Implement Display + Debug traits
  - _Requirements: R3.1_

- [ ] 7.2 Implement error-to-exception mapping
  - Function: `impl ImageProcessingError { fn to_jni_exception(&self) -> &'static str }`
  - Map Rust errors to Java exception types
  - _Requirements: R3.1_

- [ ] 7.3 Create panic catch wrapper
  - Wrap all JNI functions with `catch_unwind`
  - Log panics to Kotlin via JNI
  - Return error instead of crashing
  - _Requirements: R3.2_

- [ ] 7.4 Write FFI boundary tests
  - Test: Null array handling
  - Test: Invalid dimensions (0 width/height)
  - Test: Negative radii
  - Test: Array size overflow
  - Benchmark: JNI overhead (<1ms per call)
  - _Requirements: R3.2, R5.1_

### 8. Testing & Benchmarks

- [ ] 8.1 Set up property-based testing
  - Configure Proptest generators for pixels, matrices, etc.
  - Write Property 1-5 tests (correctness properties)
  - Target: 100+ test iterations per property
  - _Requirements: R5.1_

- [ ] 8.2 Set up Criterion benchmarks
  - Create benchmark suite comparing Rust vs C++
  - Benchmark: Blur, color adjust, effects, transforms
  - Report: throughput (pixels/sec), latency (ms)
  - _Requirements: R5.3_

- [ ] 8.3 Write numerical accuracy tests
  - Compare Rust output vs C++ reference pixel-by-pixel
  - Tolerance: ±1 per channel
  - Report: max error, RMS error, failure rate
  - _Requirements: R5.2_

- [ ] 8.4 Measure code coverage
  - Use tarpaulin: `cargo tarpaulin --release`
  - Target: ≥90% coverage
  - Identify untested branches
  - _Requirements: R5.1_

- [ ] 8.5 Run stress tests
  - Load test: 100 consecutive operations
  - Concurrent test: 10 threads × 10 blur calls
  - Memory test: Check for leaks (ASAN if available)
  - _Requirements: R5.5_

### 9. Build & Integration

- [ ] 9.1 Verify Cargo.toml produces warnings-free build
  - Command: `cargo clippy --release`
  - Fix all warnings (naming, style, etc.)
  - _Requirements: R6.1_

- [ ] 9.2 Test multi-ABI compilation
  - Build for all 4 ABIs via CMake/Gradle
  - Verify binary sizes (+3-5MB per ABI)
  - Check link time (should add <30s)
  - _Requirements: R4.1, R4.2_

- [ ] 9.3 Verify backward compatibility
  - Existing Kotlin FpNative.kt requires zero changes
  - Function signatures match C++ originals
  - Fallback to C++ if Rust lib fails to load
  - _Requirements: R2.3.3_

- [ ] 9.4 Integration test on device
  - Deploy APK to 2+ physical devices (Pixel, Samsung)
  - Run filter operations (blur, color adjust, effects)
  - Run geometry operations (transforms, hit detection)
  - Verify no crashes, correct output
  - _Requirements: R5.5_

### 10. Documentation & Optimization

- [ ] 10.1 Add inline code comments
  - Document each public function (parameters, return)
  - Comment complex algorithms (blur kernel, transforms)
  - Note SIMD reasoning where applied
  - _Requirements: R6.1_

- [ ] 10.2 Write architecture document
  - Module structure diagram
  - Build flow: Gradle → CMake → Cargo → Rust
  - Thread safety guarantees (Rayon, nalgebra)
  - Known limitations
  - _Requirements: R6.2_

- [ ] 10.3 Write JNI binding guide
  - Function signatures with Kotlin equivalent
  - Error handling codes
  - Array size limits
  - Performance tuning tips
  - _Requirements: R6.3_

- [ ] 10.4 Profile hot paths
  - Identify functions consuming >80% time
  - Apply micro-optimizations (SIMD hints, etc.)
  - Measure impact
  - _Requirements: R5.3_

- [ ] 10.5 Final performance validation
  - Blur: target ≥250M pixels/sec (1920×1080, r=10)
  - Color adjust: target ≥130M pixels/sec
  - Transforms: target ≥1.5x faster vs Java Math
  - Hit detection: target ≥1.2x faster
  - Overall: 20-50% performance improvement
  - _Requirements: R1.1, R1.2, R2.1, R2.2, R5.3_

---

## Task Dependency Graph

The task execution follows this dependency graph:

```json
{
  "waves": [
    { "id": 0, "tasks": ["1.1", "1.2", "1.3", "1.4", "1.5"] },
    { "id": 1, "tasks": ["2.1", "2.2", "2.3", "2.4", "2.5", "2.6", "3.1", "3.2", "3.3", "3.4", "3.5", "3.6", "3.7", "3.8", "3.9", "4.1", "4.2", "4.3", "4.4", "4.5", "4.6"] },
    { "id": 2, "tasks": ["5.1", "5.2", "5.3", "5.4", "5.5", "5.6", "6.1", "6.2", "6.3", "6.4", "6.5", "6.6"] },
    { "id": 3, "tasks": ["7.1", "7.2", "7.3", "7.4"] },
    { "id": 4, "tasks": ["8.1", "8.2", "8.3", "8.4", "8.5"] },
    { "id": 5, "tasks": ["9.1", "9.2", "9.3", "9.4"] },
    { "id": 6, "tasks": ["10.1", "10.2", "10.3", "10.4", "10.5"] }
  ]
}
```

**Rationale:**
- **Wave 0**: Setup (Cargo, CMake) must complete first
- **Wave 1**: Image processing (blur, color, effects) can be done in parallel
- **Wave 2**: Geometric math (transforms, hit detection) depends on Wave 0 setup
- **Wave 3**: JNI bindings depend on all implementation modules (Wave 1-2)
- **Wave 4**: Testing depends on JNI bindings complete
- **Wave 5**: Build & integration testing depends on all code complete
- **Wave 6**: Documentation & optimization is final phase

---

## Effort Estimate

| Phase | Effort | Duration |
|-------|--------|----------|
| Setup | 4 hours | 1 day |
| Image Processing | 16 hours | 2 days |
| Geometric Math | 8 hours | 1 day |
| JNI Bindings | 8 hours | 1 day |
| Testing | 16 hours | 2 days |
| Integration | 6 hours | 1 day |
| Optimization | 8 hours | 1 day |
| Documentation | 6 hours | 1 day |
| **Total** | **72 hours** | **~10 working days** |

---

## Notes

**Key Implementation Principles:**

1. **Incremental Validation**: After each section (Blur, Color Adjust, etc.), run unit tests before proceeding to next section. This catches errors early.

2. **Rayon Parallelization**: Always use `into_par_iter()` for large pixel batches. Rayon handles thread scheduling automatically (no manual thread management).

3. **Zero-Copy JNI**: Use `jni` crate's `get_int_array_elements()` for direct array access. Never allocate intermediate buffers on JNI boundary.

4. **Error Handling**: All public functions return `Result<T, Error>`. JNI boundary wraps in `catch_unwind()` to prevent panics from reaching JVM.

5. **Testing Discipline**: Write tests *before* optimization. Correctness first, speed second. Use property-based tests to catch edge cases.

6. **Benchmark Comparison**: Always compare Rust vs C++ on same image/parameters. Use `criterion` for statistical rigor.

7. **Code Comments**: Explain *why*, not what. Rust code is self-documenting; focus on algorithm choices, SIMD reasoning, parallelization strategy.

8. **Build Verification**: After each major section (1, 5, 7, etc.), verify build succeeds on all 4 ABIs before proceeding.

---

## Success Criteria

Phase 1 is complete when:

✅ All 10 task groups completed and verified  
✅ No compiler warnings (`cargo clippy` clean)  
✅ 90%+ code coverage (tarpaulin report)  
✅ All 5 correctness properties pass  
✅ Performance targets met (20-50% improvement)  
✅ Device testing on 2+ physical devices successful  
✅ Build succeeds on all 4 ABIs  
✅ Documentation complete (inline, architecture, JNI guide)  
