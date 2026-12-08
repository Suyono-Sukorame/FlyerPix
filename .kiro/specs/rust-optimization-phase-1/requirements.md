# Requirements Document

## Introduction

FlyerPix is an Android image editor with performance-critical operations in pixel processing and geometric math. Current C++ native engine provides solid baseline, but Rust offers opportunities for safer code, better parallelization, and auto-vectorization.

**Phase 1 Goal**: Migrate image processing filters (blur, color adjustments, effects) and geometric math operations from C++ to Rust.

**Scope**: Two critical components:
1. **Image Processing Engine** – Gaussian blur, color matrix adjustments, noise & vignette effects
2. **Geometric Math Engine** – 3D transformations, hit detection, matrix operations

**Expected Outcome**: 20-50% performance improvement with improved memory safety and maintainability.

---

## Requirements

### Image Processing Engine

**WHERE** pixel-level image operations are performed (blur, color adjust, effects),  
**WHEN** user applies filters to canvas or exports image,  
**THEN** the system SHALL process pixels using optimized Rust implementation with:

- **R1.1** Gaussian blur 2-pass algorithm
  - Input: IntArray pixels (RGBA8888), width, height, radius
  - Output: Modified pixels in-place
  - Performance: ≥ 30% faster than current C++ implementation
  - Precision: Pixel output bitwise identical to reference implementation
  - **Validates**: OPSI 1 blur component

- **R1.2** Color matrix adjustments (brightness, contrast, saturation, hue, exposure, highlights, shadows, temperature, tint, gamma, vibrance)
  - Input: IntArray pixels (RGBA8888), adjustment parameters (12 total)
  - Output: Modified pixels in-place
  - Performance: ≥ 30% faster than current C++ implementation
  - Precision: Output matches reference within ±1 per channel (8-bit)
  - **Validates**: OPSI 1 color adjustment component

- **R1.3** Noise & vignette overlay effects
  - Input: IntArray pixels (quarter resolution), noise alpha, seed, vignette flag
  - Output: Modified pixels in-place with optional radial darkening
  - Performance: ≥ 20% faster than current C++ implementation
  - Noise pattern: Deterministic per seed (reproducible)
  - **Validates**: OPSI 1 effects component

- **R1.4** Multi-threaded processing
  - Use Rayon thread pool for per-scanline or per-pixel parallelization
  - Thread count: Auto-detect (or configurable)
  - No manual lock contention
  - Performance: ≥ 1.8x speedup on quad-core CPU (measured vs single-threaded)

- **R1.5** Zero-copy pixel marshalling
  - Rust code accesses Kotlin IntArray directly (no intermediate allocations)
  - No extra bitmap copies during filter processing
  - Memory overhead: < 2% vs current implementation

---

### Geometric Math Engine

**WHERE** 3D transformations, hit detection, or matrix operations are performed,  
**WHEN** user rotates/scales 3D layers, moves shapes, or performs collision detection,  
**THEN** the system SHALL compute geometry using optimized Rust math with:

- **R2.1** 3D → 2D projection transforms
  - Input: 3D point (x, y, z), 4×4 transformation matrix
  - Output: 2D projected point (x, y) or homogeneous coordinates
  - Ops: Matrix multiplication, perspective division
  - Performance: ≥ 1.5x faster than current Java Math.toRadians/cos/sin
  - Precision: Results match Java Math library within ±0.001 (floating-point tolerance)
  - **Validates**: OPSI 3 3D transforms component

- **R2.2** Hit detection operations
  - Point-in-polygon (for irregular selections)
  - Circle-rectangle collision (for circular handles)
  - Input: Geometry coordinates (floats), transformed points
  - Output: Boolean collision result or closest point
  - Performance: ≥ 1.2x faster than current hypot() calls
  - **Validates**: OPSI 3 hit detection component

- **R2.3** Auto-vectorized math operations
  - Use nalgebra crate with SIMD backend
  - Compiler auto-vectorizes common patterns (dot products, matrix-vector multiply)
  - Fallback: Scalar code if SIMD unavailable (always correct)
  - Performance: 2-4x speedup on batch operations (10+ transforms)

---

### JNI Integration & Interoperability

**WHERE** Rust code interfaces with Kotlin/Java layer,  
**WHEN** filters are applied or geometry is computed,  
**THEN** the system SHALL provide:

- **R3.1** JNI function declarations for each Rust module
  - Function signatures: Match existing FpNative.kt interface
  - Parameter marshalling: IntArray, float arrays, primitive types
  - Return values: void (in-place) or Result<T> for error handling
  - **Validates**: Phase 1 JNI binding requirement

- **R3.2** Zero overhead FFI boundary
  - No additional allocations when crossing JNI boundary
  - Latency: < 1ms per JNI call (measured on target device)
  - **Validates**: Performance overhead acceptance

- **R3.3** Backward compatibility
  - Rust code replaces C++ function-for-function
  - Existing Kotlin call sites require zero changes
  - Fallback: If Rust library fails to load, use C++ implementation
  - **Validates**: Safe migration strategy

---

### Build & Deployment

**WHERE** build system processes Rust code,  
**WHEN** `./gradlew build` is invoked,  
**THEN** the system SHALL:

- **R4.1** Compile Rust code for 4 ABIs
  - arm64-v8a (primary target)
  - armeabi-v7a (older devices)
  - x86 (emulator)
  - x86_64 (emulator)
  - Build tool: `cargo` via `cc-rs` integration with CMake
  - **Validates**: Multi-architecture support

- **R4.2** Generate optimized binaries
  - Release build: `-C opt-level=3`, `-C lto=fat` (Link Time Optimization)
  - Debug build: Normal Rust defaults (for debugging)
  - Binary size impact: +3-5MB per ABI (compressed in APK)
  - **Validates**: OPSI 1 build output requirement

- **R4.3** Integrate with NDK build system
  - Use `cc-rs` to invoke Rust compiler from Gradle
  - CMakeLists.txt references Rust library target
  - Incremental builds: Reuse Rust artifacts if unchanged
  - **Validates**: CI/CD integration

---

### Testing & Validation

**WHERE** correctness and performance of Rust code are verified,  
**WHEN** unit tests run or benchmarks execute,  
**THEN** the system SHALL:

- **R5.1** Unit tests for each function
  - Blur: 5+ test cases (edge cases, different radii)
  - Color adjust: 10+ cases (each parameter, combinations)
  - Effects: 5+ cases (noise, vignette)
  - Geometry: 10+ cases (transforms, collisions)
  - Coverage: ≥ 90% code coverage (measured by tarpaulin)
  - **Validates**: Correctness before deployment

- **R5.2** Numerical accuracy tests
  - Compare Rust output vs C++ reference (pixel-by-pixel)
  - Tolerance: ±1 per channel (8-bit) due to rounding differences
  - Report: Max error, RMS error, failure rate
  - **Validates**: OPSI 1 precision requirement

- **R5.3** Performance benchmarks
  - Blur: 1920×1080 image, radius=10 → measure throughput (pixels/sec)
  - Color adjust: Same image, all 12 parameters → measure ops/sec
  - Transforms: 1000 matrix multiplications → measure ops/sec
  - Comparison: Rust vs C++ vs Java reference
  - Target: Rust ≥ 20% faster than C++ baseline
  - **Validates**: OPSI 1 speedup goal (2-3x over reference, ≥30% over C++)

- **R5.4** Memory profiling
  - Heap allocations during filter processing: < 1MB per operation
  - No memory leaks (checked via ASAN if available)
  - Cache coherency: Verify no excessive cache misses
  - **Validates**: Memory safety requirement

- **R5.5** Device testing
  - Minimum 2 physical devices (Pixel 4+, Samsung Galaxy S10+)
  - Emulators: arm64-v8a, x86_64 variants
  - Load test: 100 consecutive filter operations → no crashes
  - **Validates**: Real-world reliability

---

### Documentation

**WHERE** developers maintain or extend Rust code,  
**WHEN** reviewing or modifying image processing logic,  
**THEN** the system SHALL provide:

- **R6.1** Inline code comments
  - Each public function: Parameter descriptions, return semantics
  - Complex algorithms: Step-by-step explanation (blur kernel, math operations)
  - SIMD notes: Why vectorization applied, expected speedup

- **R6.2** Architecture document
  - Module structure: image_processing/, geometric_math/, jni_bindings/
  - Build flow: Cargo → cc-rs → CMake → NDK → APK
  - Thread safety: Rayon guarantees, nalgebra immutability
  - **Validates**: Maintenance readiness

- **R6.3** JNI binding guide
  - Function signatures with Kotlin equivalent
  - Error handling codes
  - Known limitations (e.g., max array size)
  - **Validates**: Integration documentation

---

## Acceptance Criteria

The spec is complete when:

- ✅ All R1-R6 requirements specified in measurable terms
- ✅ Performance targets quantified (speedup %, throughput)
- ✅ Error handling and edge cases described
- ✅ Build & test strategy defined
- ✅ No ambiguity on "done" for Phase 1

---

## Glossary

| Term | Definition |
|------|-----------|
| **JNI** | Java Native Interface – bridge between Kotlin/Java and C/Rust code |
| **FFI** | Foreign Function Interface – Rust code calling C/native libs |
| **SIMD** | Single Instruction Multiple Data – vectorization for parallel pixel processing |
| **Rayon** | Rust parallelization library for data-parallel operations |
| **nalgebra** | Rust math library with SIMD backend for linear algebra |
| **RGBA8888** | 32-bit pixel format (8 bits each for red, green, blue, alpha) |
| **LRU Cache** | Least Recently Used eviction policy for layer caching |
| **Unsafe** | Rust code block allowing low-level operations (memory-unsafe) |
| **Cargo** | Rust package manager and build system |
| **cc-rs** | Rust crate for invoking C/C++ compiler from build script |

---

## Out of Scope (Phase 2+)

- Layer blending engine & LRU cache (Phase 2)
- GPU compute via Vulkan (Phase 5)
- Project serialization optimization (Phase 4)
- Performance profiling infrastructure (future)

---

## Dependencies

- **Existing C++ engine**: Current blur/color-adjust/effects implementation (reference for correctness)
- **NDK**: Android NDK r25+ with Rust support
- **Cargo**: Rust package manager + toolchain
- **JNI library**: jni crate (Rust FFI bindings)
- **Parallelization**: Rayon crate (thread pool)
- **Math**: nalgebra crate (SIMD math)

---

## Notes

- All Rust code must compile with `cargo test --release` without warnings
- Benchmarks must run on CI (GitHub Actions or equivalent)
- Fallback: If Rust lib fails to load at runtime, Kotlin falls back to C++ (no crashes)
- Security: All unsafe code must be audited (use sparingly, document reasons)
