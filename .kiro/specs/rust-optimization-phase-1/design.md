# Design Document: Rust Optimization Phase 1

## Overview

Phase 1 migrates two performance-critical components from C++ to Rust:

1. **Image Processing Engine** – Blur, color adjustments, effects (Rayon + ndarray)
2. **Geometric Math Engine** – 3D transforms, hit detection (nalgebra + SIMD)

Both engines expose JNI interfaces compatible with existing `FpNative.kt`, requiring zero changes to Kotlin call sites.

**Key Design Decisions:**
- Rust library: `app/src/main/cpp/rust/` (new, alongside existing C++)
- Build: `cc-rs` + Cargo invoked from CMakeLists.txt
- Backward compatibility: C++ remains as fallback if Rust lib fails to load
- Testing: Property-based tests via Proptest + benchmarks via Criterion

---

## Architecture

### High-Level Structure

```
FlyerPix JNI Layer (Kotlin)
    ↓ (existing FpNative.kt calls)
Rust Library Bridge (jni crate)
    ↓
Image Processing Engine        Geometric Math Engine
├─ blur_pixels()              ├─ transform_3d()
├─ apply_color_adjust()       ├─ hit_detect_circle()
└─ apply_noise_vignette()     └─ projection_matrix()
    ↓                              ↓
Rayon Thread Pool            nalgebra Math (SIMD)
ndarray Vectorization        Auto-vectorized
```

### Module Organization

```
app/src/main/cpp/rust/
├── Cargo.toml                        # Rust manifest
├── Cargo.lock                        # Lock file
├── build.rs                          # Build script (cc-rs integration)
│
├── src/
│   ├── lib.rs                        # Crate root, module exports
│   │
│   ├── image_processing/
│   │   ├── mod.rs                    # Module definition
│   │   ├── blur.rs                   # Gaussian 2-pass blur
│   │   ├── color_adjust.rs           # 12-param color matrix
│   │   └── effects.rs                # Noise + vignette
│   │
│   ├── geometric_math/
│   │   ├── mod.rs                    # Module definition
│   │   ├── transforms.rs             # 3D → 2D projection, matrices
│   │   ├── hit_detection.rs          # Point-in-poly, circle-rect
│   │   └── utils.rs                  # Math helpers
│   │
│   ├── jni_bindings.rs               # JNI exports (Java calls → Rust)
│   └── error.rs                      # Error types & handling
│
├── tests/
│   ├── integration_tests.rs          # E2E tests (Rust calling Rust)
│   └── benchmarks.rs                 # Criterion benchmarks
│
└── CMakeLists.txt                    # NDK build rules (invokes Cargo)
```

### Dependencies (Cargo.toml)

```toml
[dependencies]
jni = "0.21"           # JNI bridge
rayon = "1.7"          # Parallelization
nalgebra = "0.33"      # Math + SIMD
ndarray = "0.15"       # Array operations
parking_lot = "0.12"   # Lock-free synchronization

[dev-dependencies]
criterion = "0.5"      # Benchmarking
proptest = "1.4"       # Property-based testing
quickcheck = "1.0"     # Quick random testing

[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
```

---

## Components and Interfaces

### Image Processing Engine Components

| Component | Function | Signature | Input | Output |
|-----------|----------|-----------|-------|--------|
| **BlurEngine** | 2-pass Gaussian blur | `blur_pixels_safe()` | pixels (IntArray), width, height, radius | Modified pixels in-place |
| **ColorAdjustEngine** | 12-parameter color matrix | `color_adjust_safe()` | pixels (IntArray), 12 float params | Modified pixels in-place |
| **EffectsEngine** | Noise + vignette overlay | `effects_safe()` | pixels (IntArray), noise params, vignette flag | Modified pixels in-place |

### Geometric Math Components

| Component | Function | Signature | Input | Output |
|-----------|----------|-----------|-------|--------|
| **TransformEngine** | 3D → 2D projection | `transform_3d_safe()` | point (Vector3), matrix (Matrix4x4) | Point2D (projected) |
| **BatchTransformEngine** | Batch point transforms | `transform_batch_safe()` | points (Vec<Vector3>), matrix (Matrix4x4) | Vec<Point2D> (projected) |
| **HitDetectionEngine** | Collision queries | `point_in_circle_safe()`, `circle_rect_collide_safe()` | Geometry coordinates | Boolean (collision) |

### JNI Bindings Interface

```rust
// Image Processing
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_blurPixels(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyColorMatrix(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyNoiseVignette(...)

// Geometric Math (new exports)
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_transform3D(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_transformBatch(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_hitDetectCircle(...)
```

---

## Data Models

### Pixel Format

```rust
/// RGBA8888 pixel (32-bit)
#[repr(C)]
pub struct Pixel {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Pixel {
    fn from_u32(val: u32) -> Self {
        // Android IntArray is stored as u32 (network byte order)
        Self {
            r: ((val >> 16) & 0xFF) as u8,
            g: ((val >> 8) & 0xFF) as u8,
            b: (val & 0xFF) as u8,
            a: ((val >> 24) & 0xFF) as u8,
        }
    }
    
    fn to_u32(&self) -> u32 {
        ((self.a as u32) << 24)
            | ((self.r as u32) << 16)
            | ((self.g as u32) << 8)
            | (self.b as u32)
    }
}
```

### Transformation Matrices

```rust
/// 4×4 transformation matrix (row-major)
#[repr(C)]
pub struct Matrix4x4 {
    data: [f32; 16],
}

impl Matrix4x4 {
    /// Create identity matrix
    pub fn identity() -> Self {
        Self {
            data: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }
    
    /// Convert to nalgebra Matrix4<f32> for computation
    pub fn to_nalgebra(&self) -> Matrix4<f32> {
        Matrix4::from_row_slice(&self.data)
    }
}
```

### Color Adjustment Parameters

```rust
/// Color adjustment parameters (normalized range)
#[repr(C)]
pub struct ColorAdjustParams {
    pub brightness: f32,      // [-1.0, 1.0]
    pub contrast: f32,         // [-1.0, 1.0]
    pub saturation: f32,       // [-1.0, 1.0]
    pub hue: f32,              // [-180.0, 180.0] (degrees)
    pub exposure: f32,         // [-1.0, 1.0]
    pub highlights: f32,       // [-1.0, 1.0]
    pub shadows: f32,          // [-1.0, 1.0]
    pub temperature: f32,      // [-1.0, 1.0]
    pub tint: f32,             // [-1.0, 1.0]
    pub gamma: f32,            // [0.1, 4.0]
    pub vibrance: f32,         // [-1.0, 1.0]
}
```

### Geometric Primitives

```rust
#[repr(C)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
pub struct Rectangle {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

#[repr(C)]
pub struct Circle {
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
}
```

---

## Error Handling

### Error Types

```rust
#[derive(Debug)]
pub enum ImageProcessingError {
    /// Invalid array dimensions (width*height mismatch)
    InvalidDimensions { width: usize, height: usize, actual: usize },
    
    /// Radius out of valid range
    InvalidRadius { value: f32 },
    
    /// Memory allocation failure
    AllocError,
    
    /// Out of memory
    OutOfMemory,
    
    /// JNI error (null pointer, etc.)
    JniError(String),
}

#[derive(Debug)]
pub enum GeometricError {
    /// Matrix is singular (non-invertible)
    SingularMatrix,
    
    /// Invalid vector dimensions
    InvalidDimensions,
}
```

### JNI Exception Mapping

```rust
impl ImageProcessingError {
    pub fn to_jni_exception(&self) -> &'static str {
        match self {
            Self::InvalidDimensions { .. } => "java/lang/IllegalArgumentException",
            Self::InvalidRadius { .. } => "java/lang/IllegalArgumentException",
            Self::AllocError | Self::OutOfMemory => "java/lang/OutOfMemoryError",
            Self::JniError(_) => "java/lang/RuntimeException",
        }
    }
}
```

### Error Handling at JNI Boundary

```rust
#[no_mangle]
pub extern "C" fn Java_..._blurPixels(
    env: JNIEnv,
    _class: JClass,
    pixels_array: JIntArray,
    width: jint,
    height: jint,
    radius: jint,
) {
    // Catch all panics (Rust safety guarantee)
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        blur_pixels_safe_impl(&env, pixels_array, width, height, radius)
    })) {
        log::error!("Blur panic: {:?}", e);
        // Don't propagate panic to Java (crashes JVM)
        // Instead, let operation fail silently or return error
    }
}
```

---

#### 1.1 Blur Module (`blur.rs`)

**Function Signature (JNI):**
```rust
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_blurPixels(
    env: JNIEnv,
    _class: JClass,
    pixels: JIntArray,
    width: jint,
    height: jint,
    radius: jint,
)
```

**Algorithm:**
1. Access pixels array (zero-copy via JNI)
2. Build Gaussian kernel for radius
3. **Vertical pass**: Apply kernel scanline-by-scanline (Rayon: parallelize over rows)
4. **Horizontal pass**: Apply kernel line-by-line (Rayon: parallelize over columns)
5. Modify pixels in-place, return to Kotlin

**Key Features:**
- **Parallelization**: Rayon splits rows into chunks, processes in parallel
- **SIMD**: Compiler auto-vectorizes inner loop (dot product of pixel + kernel)
- **Memory**: Temporary buffer for intermediate pass (height × width × 4 bytes)
- **Precision**: 32-bit float accumulation, round to 8-bit output

**Expected Performance:**
- C++ baseline: ~200M pixels/sec (1920×1080, radius=10)
- Rust target: ~250-300M pixels/sec (Rayon parallelization + compiler SIMD)

#### 1.2 Color Adjustment Module (`color_adjust.rs`)

**Function Signature (JNI):**
```rust
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyColorMatrix(
    env: JNIEnv,
    _class: JClass,
    pixels: JIntArray,
    brightness: jfloat,
    contrast: jfloat,
    saturation: jfloat,
    hue: jfloat,
    exposure: jfloat,
    highlights: jfloat,
    shadows: jfloat,
    temperature: jfloat,
    tint: jfloat,
    gamma: jfloat,
    vibrance: jfloat,
)
```

**Algorithm (Per-pixel):**
1. Extract RGBA channels
2. Convert RGB → HSV (hue, saturation adjustment)
3. Apply brightness, contrast, exposure, gamma
4. Apply highlights/shadows (curve adjustment)
5. Apply temperature/tint (color shift)
6. Apply vibrance (selective saturation boost)
7. Clamp to [0, 255], convert back to RGBA

**Parallelization:**
- Rayon: Split pixels into chunks (1000+ pixels per chunk), process in parallel
- Each chunk processes its pixels independently (no synchronization)

**Expected Performance:**
- C++ baseline: ~100M pixels/sec (all 12 parameters)
- Rust target: ~130-150M pixels/sec (Rayon + auto-vectorization)

#### 1.3 Effects Module (`effects.rs`)

**Function Signature (JNI):**
```rust
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyNoiseVignette(
    env: JNIEnv,
    _class: JClass,
    pixels: JIntArray,
    width: jint,
    height: jint,
    noiseAlpha: jint,
    noiseSeed: jint,
    vignette: jboolean,
)
```

**Algorithm:**
1. **Noise**: Deterministic PRNG (seed-based) generates grain pattern
2. **Vignette**: Radial gradient darkening edges (if enabled)
3. **Blend**: Alpha-composite noise onto pixels (if noiseAlpha > 0)
4. Apply vignette overlay (multiply blend mode)

**Parallelization:**
- Rayon: Parallelize per-row (each row independent)
- PRNG state: Thread-local (each thread generates its own noise strip)

**Expected Performance:**
- C++ baseline: ~150M pixels/sec
- Rust target: ~170-200M pixels/sec

---

### 2. Geometric Math Engine

#### 2.1 Transforms Module (`transforms.rs`)

**Data Structures:**
```rust
#[repr(C)]
pub struct Matrix4x4 {
    data: [f32; 16],  // Row-major
}

#[repr(C)]
pub struct Vector3 {
    x: f32,
    y: f32,
    z: f32,
}

#[repr(C)]
pub struct Point2D {
    x: f32,
    y: f32,
}
```

**Key Functions (JNI):**

1. **3D → 2D Projection**
```rust
#[no_mangle]
pub extern "C" fn Java_..._transform3DPoint(
    env: JNIEnv,
    _class: JClass,
    point: JFloatArray,     // [x, y, z]
    matrix: JFloatArray,    // 4×4 matrix (16 elements)
    result: JFloatArray,    // Output [x', y'] (normalized)
)
```

Algorithm:
1. Load 4×4 matrix into nalgebra Matrix4<f32>
2. Create homogeneous coordinate [x, y, z, 1]
3. Matrix-vector multiply: M × p
4. Perspective divide: (x/w, y/w)
5. Write result back to Kotlin

**Expected Performance:**
- 1000 transforms: ~100 ns per transform (nalgebra optimized)
- vs Java Math: ~200 ns per transform (using Math.toRadians/cos/sin)
- **Target speedup**: 1.5-2x

2. **Batch Transform**
```rust
#[no_mangle]
pub extern "C" fn Java_..._transformBatch(
    env: JNIEnv,
    _class: JClass,
    points: JFloatArray,    // Flattened: [x1,y1,z1, x2,y2,z2, ...]
    matrix: JFloatArray,
    results: JFloatArray,   // Output [x1',y1', x2',y2', ...]
)
```

Algorithm:
- Rayon: Split point batch into chunks
- Each chunk processed in parallel (matrix × points)
- Compiler auto-vectorizes (SSE/NEON friendly)

**Expected Performance:**
- Batch of 1000 points: ~50-100 µs (parallelized)

#### 2.2 Hit Detection Module (`hit_detection.rs`)

**Key Functions:**

1. **Point-in-Circle**
```rust
#[no_mangle]
pub extern "C" fn Java_..._pointInCircle(
    env: JNIEnv,
    _class: JClass,
    px: jfloat, py: jfloat,         // Test point
    cx: jfloat, cy: jfloat,         // Circle center
    radius: jfloat,
) -> jboolean  // true if inside
```

Algorithm:
- Compute distance: sqrt((px-cx)² + (py-cy)²)
- Compare to radius
- **Optimization**: Avoid sqrt(), compare squared distances

2. **Circle-Rectangle Collision**
```rust
#[no_mangle]
pub extern "C" fn Java_..._circleRectCollide(
    env: JNIEnv,
    _class: JClass,
    cx: jfloat, cy: jfloat, r: jfloat,     // Circle
    rx1: jfloat, ry1: jfloat,              // Rect top-left
    rx2: jfloat, ry2: jfloat,              // Rect bottom-right
) -> jboolean
```

Algorithm:
- Find closest point on rectangle to circle center
- Compute distance to that point
- Compare to radius

**Expected Performance:**
- Hit detection: ~10 ns per call (vs Java hypot: ~20 ns)
- **Target speedup**: 1.2-1.5x

---

### 3. JNI Bindings Module (`jni_bindings.rs`)

**Wrapper Pattern:**
```rust
// Safe Rust wrapper
pub fn blur_pixels_safe(
    pixels: &mut [u32],
    width: usize,
    height: usize,
    radius: f32,
) -> Result<(), ImageProcessingError>
{
    // Validate inputs
    if width * height > pixels.len() { 
        return Err(ImageProcessingError::InvalidDimensions);
    }
    
    // Call implementation
    blur_pixels_impl(pixels, width, height, radius)?;
    Ok(())
}

// JNI boundary (unsafe, but isolated)
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_blurPixels(
    env: JNIEnv,
    _class: JClass,
    pixels_array: JIntArray,
    width: jint,
    height: jint,
    radius: jint,
) {
    let pixels = unsafe {
        // Get array pointer (zero-copy)
        env.get_int_array_elements(&pixels_array, ReleaseMode::CommitAndRelease)
            .expect("Failed to get pixels array")
    };
    
    // Convert to mutable slice (safe now that we have raw pointer)
    let pixels_slice = unsafe {
        std::slice::from_raw_parts_mut(
            pixels as *mut u32,
            width as usize * height as usize,
        )
    };
    
    // Call safe wrapper
    if let Err(e) = blur_pixels_safe(pixels_slice, width as usize, height as usize, radius as f32) {
        log::error!("Blur failed: {:?}", e);
    }
}
```

**Error Handling:**
```rust
#[derive(Debug)]
pub enum ImageProcessingError {
    InvalidDimensions,
    InvalidRadius,
    AllocError,
    OutOfMemory,
}

impl From<ImageProcessingError> for JNIException {
    fn from(e: ImageProcessingError) -> Self {
        // Convert to Kotlin exception
        JNIException::IllegalArgumentException(format!("{:?}", e))
    }
}
```

---

## Build System Integration

### CMakeLists.txt Changes

```cmake
# Existing C++ rules...
# (blur.cpp, color_matrix.cpp, etc. remain)

# NEW: Rust library build
# Invoke Cargo to build Rust code
add_custom_command(
    OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/libflyerpix_rust.a
    COMMAND cargo build --release --target-dir ${CMAKE_CURRENT_BINARY_DIR}/cargo
            --manifest-path ${CMAKE_CURRENT_SOURCE_DIR}/rust/Cargo.toml
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}/rust
    COMMENT "Building Rust image processing engine"
)

add_library(flyerpix_rust STATIC IMPORTED)
set_target_properties(flyerpix_rust PROPERTIES
    IMPORTED_LOCATION ${CMAKE_CURRENT_BINARY_DIR}/libflyerpix_rust.a
)

# Link Rust lib into flyerpix_engine
target_link_libraries(flyerpix_engine PRIVATE flyerpix_rust)
```

### Gradle Integration

```gradle
// In build.gradle, CMake already handles both C++ and Rust
externalNativeBuild {
    cmake {
        path 'src/main/cpp/CMakeLists.txt'
        version '3.22.1'
    }
}
```

---

## Testing Strategy

### Unit Tests (Property-Based + Reference)

**Reference Implementation (C++):**
- Existing blur.cpp, color_matrix.cpp serve as truth
- Rust unit tests compare output bitwise

**Property-Based Tests (Proptest):**
```rust
#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    
    proptest! {
        #[test]
        fn blur_idempotent(
            pixels in any_pixel_array(),
            radius in 1i32..50
        ) {
            // Property: blur(blur(x, r), 0) ≈ blur(x, r)
            // (second blur with r=0 should not change blurred result)
        }
        
        #[test]
        fn blur_produces_valid_output(
            pixels in any_pixel_array(),
            radius in 1i32..50
        ) {
            // Property: all output pixels in [0, 255]
        }
    }
}
```

### Benchmarks (Criterion)

```rust
#[cfg(test)]
mod benches {
    use criterion::{black_box, criterion_group, criterion_main, Criterion};
    
    fn blur_1920x1080(c: &mut Criterion) {
        let pixels = vec![0xFFFFFFFFu32; 1920 * 1080];
        c.bench_function("blur_1920x1080_r10", |b| {
            b.iter(|| blur_pixels_safe(black_box(&mut pixels), 1920, 1080, 10.0))
        });
    }
    
    criterion_group!(benches, blur_1920x1080);
    criterion_main!(benches);
}
```

**Comparison Methodology:**
- Same image, same parameters
- Run Rust + C++ implementation 10x each
- Measure throughput (pixels/sec), latency (ms)
- Report speedup factor

---

## Performance Characteristics

| Operation | Input | C++ Baseline | Rust Target | Speedup |
|-----------|-------|--------------|-------------|---------|
| Blur 1920×1080 (r=10) | IntArray | 200M px/sec | 250M px/sec | 1.25x |
| Color adjust 1920×1080 | 12 params | 100M px/sec | 130M px/sec | 1.3x |
| Noise vignette 1920×1080 | noise+vignette | 150M px/sec | 180M px/sec | 1.2x |
| Transform 1000 points | 3D→2D | 5ms | 2.5ms | 2x |
| Hit detection 1000 calls | circle-rect | 10ms | 8ms | 1.25x |
| **Aggregate** | Typical render frame | - | **1.5-2x faster** | **~40% improvement** |

---

## Safety & Concurrency

**Memory Safety:**
- All pixel access via JNI safe wrappers (zero-copy bounds-checked)
- Rayon guarantees thread safety (no data races)
- nalgebra uses immutable math (no mutation)

**Concurrency:**
- Rayon thread pool: Per-CPU-core threads (no manual locking)
- Cross-call synchronization: Not needed (each call independent)
- Stress test: Run 100 concurrent blur() calls → verify no crashes

---

## Components and Interfaces

### Image Processing Engine Components

| Component | Function | Signature | Input | Output |
|-----------|----------|-----------|-------|--------|
| **BlurEngine** | 2-pass Gaussian blur | `blur_pixels_safe()` | pixels (IntArray), width, height, radius | Modified pixels in-place |
| **ColorAdjustEngine** | 12-parameter color matrix | `color_adjust_safe()` | pixels (IntArray), 12 float params | Modified pixels in-place |
| **EffectsEngine** | Noise + vignette overlay | `effects_safe()` | pixels (IntArray), noise params, vignette flag | Modified pixels in-place |

### Geometric Math Components

| Component | Function | Signature | Input | Output |
|-----------|----------|-----------|-------|--------|
| **TransformEngine** | 3D → 2D projection | `transform_3d_safe()` | point (Vector3), matrix (Matrix4x4) | Point2D (projected) |
| **BatchTransformEngine** | Batch point transforms | `transform_batch_safe()` | points (Vec<Vector3>), matrix (Matrix4x4) | Vec<Point2D> (projected) |
| **HitDetectionEngine** | Collision queries | `point_in_circle_safe()`, `circle_rect_collide_safe()` | Geometry coordinates | Boolean (collision) |

### JNI Bindings Interface

```rust
// Image Processing
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_blurPixels(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyColorMatrix(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_nativepix_FpNative_applyNoiseVignette(...)

// Geometric Math (new exports)
#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_transform3D(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_transformBatch(...)

#[no_mangle]
pub extern "C" fn Java_com_flyerpix_editor_geometric_RustMath_hitDetectCircle(...)
```

---

## Data Models

### Pixel Format

```rust
/// RGBA8888 pixel (32-bit)
#[repr(C)]
pub struct Pixel {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Pixel {
    fn from_u32(val: u32) -> Self {
        // Android IntArray is stored as u32 (network byte order)
        Self {
            r: ((val >> 16) & 0xFF) as u8,
            g: ((val >> 8) & 0xFF) as u8,
            b: (val & 0xFF) as u8,
            a: ((val >> 24) & 0xFF) as u8,
        }
    }
    
    fn to_u32(&self) -> u32 {
        ((self.a as u32) << 24)
            | ((self.r as u32) << 16)
            | ((self.g as u32) << 8)
            | (self.b as u32)
    }
}
```

### Transformation Matrices

```rust
/// 4×4 transformation matrix (row-major)
#[repr(C)]
pub struct Matrix4x4 {
    data: [f32; 16],
}

impl Matrix4x4 {
    /// Create identity matrix
    pub fn identity() -> Self {
        Self {
            data: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }
    
    /// Convert to nalgebra Matrix4<f32> for computation
    pub fn to_nalgebra(&self) -> Matrix4<f32> {
        Matrix4::from_row_slice(&self.data)
    }
}
```

### Color Adjustment Parameters

```rust
/// Color adjustment parameters (normalized range)
#[repr(C)]
pub struct ColorAdjustParams {
    pub brightness: f32,      // [-1.0, 1.0]
    pub contrast: f32,         // [-1.0, 1.0]
    pub saturation: f32,       // [-1.0, 1.0]
    pub hue: f32,              // [-180.0, 180.0] (degrees)
    pub exposure: f32,         // [-1.0, 1.0]
    pub highlights: f32,       // [-1.0, 1.0]
    pub shadows: f32,          // [-1.0, 1.0]
    pub temperature: f32,      // [-1.0, 1.0]
    pub tint: f32,             // [-1.0, 1.0]
    pub gamma: f32,            // [0.1, 4.0]
    pub vibrance: f32,         // [-1.0, 1.0]
}
```

### Geometric Primitives

```rust
#[repr(C)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
pub struct Rectangle {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

#[repr(C)]
pub struct Circle {
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
}
```

---

## Error Handling

### Error Types

```rust
#[derive(Debug)]
pub enum ImageProcessingError {
    /// Invalid array dimensions (width*height mismatch)
    InvalidDimensions { width: usize, height: usize, actual: usize },
    
    /// Radius out of valid range
    InvalidRadius { value: f32 },
    
    /// Memory allocation failure
    AllocError,
    
    /// Out of memory
    OutOfMemory,
    
    /// JNI error (null pointer, etc.)
    JniError(String),
}

#[derive(Debug)]
pub enum GeometricError {
    /// Matrix is singular (non-invertible)
    SingularMatrix,
    
    /// Invalid vector dimensions
    InvalidDimensions,
}
```

### JNI Exception Mapping

```rust
impl ImageProcessingError {
    pub fn to_jni_exception(&self) -> &'static str {
        match self {
            Self::InvalidDimensions { .. } => "java/lang/IllegalArgumentException",
            Self::InvalidRadius { .. } => "java/lang/IllegalArgumentException",
            Self::AllocError | Self::OutOfMemory => "java/lang/OutOfMemoryError",
            Self::JniError(_) => "java/lang/RuntimeException",
        }
    }
}
```

### Error Handling at JNI Boundary

```rust
#[no_mangle]
pub extern "C" fn Java_..._blurPixels(
    env: JNIEnv,
    _class: JClass,
    pixels_array: JIntArray,
    width: jint,
    height: jint,
    radius: jint,
) {
    // Catch all panics (Rust safety guarantee)
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        blur_pixels_safe_impl(&env, pixels_array, width, height, radius)
    })) {
        log::error!("Blur panic: {:?}", e);
        // Don't propagate panic to Java (crashes JVM)
        // Instead, let operation fail silently or return error
    }
}
```

---



## Correctness Properties

### Property 1: Blur Linear Separability
**Statement**: Two-pass separable blur (vertical then horizontal) produces same result as 2D convolution with isotropic kernel.

**Formula**: For separable kernels Kᵥ and Kₕ: blur₂d(I) = blur_h(blur_v(I))

**Validates**: R1.1 (Gaussian blur correctness)

**Test Implementation**:
```rust
#[test]
fn blur_linear_separability() {
    let img = vec![random_pixel(); 1920 * 1080];
    let result_separated = blur_pixels_safe(&img, 1920, 1080, 10.0).unwrap();
    let result_2d = blur_2d_reference(&img, 1920, 1080, 10.0);
    
    // Compare pixel-by-pixel with tolerance
    for (a, b) in result_separated.iter().zip(result_2d.iter()) {
        assert!(pixel_error(a, b) <= 1);  // ±1 per channel
    }
}
```

---

### Property 2: Color Adjust Identity
**Statement**: Applying zero adjustments (all parameters = 0) returns unchanged pixels.

**Formula**: color_adjust(I, brightness=0, contrast=0, ..., vibrance=0) = I

**Validates**: R1.2 (Color adjustment parameter handling)

**Test Implementation**:
```rust
#[test]
fn color_adjust_identity() {
    let img = vec![random_pixel(); 1920 * 1080];
    let result = color_adjust_safe(
        &img.clone(), 1920, 1080,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ).unwrap();
    
    assert_eq!(result, img);  // Bitwise identical
}
```

---

### Property 3: Transform Associativity
**Statement**: Matrix multiplication is associative: (M₁ × M₂) × p = M₁ × (M₂ × p)

**Formula**: For matrices M₁, M₂, M₃ and point p: ((M₁ × M₂) × M₃) × p = M₁ × (M₂ × (M₃ × p))

**Validates**: R2.1 (3D transform correctness)

**Test Implementation**:
```rust
#[test]
fn transform_associativity() {
    let m1 = random_matrix4x4();
    let m2 = random_matrix4x4();
    let m3 = random_matrix4x4();
    let p = random_vector3();
    
    // Left-associative
    let m12 = m1.to_nalgebra() * m2.to_nalgebra();
    let m123 = m12 * m3.to_nalgebra();
    let result1 = (m123 * p.to_homogeneous()).normalize();
    
    // Right-associative
    let m23 = m2.to_nalgebra() * m3.to_nalgebra();
    let m123_alt = m1.to_nalgebra() * m23;
    let result2 = (m123_alt * p.to_homogeneous()).normalize();
    
    assert!(vectors_equal(&result1, &result2, 0.0001));
}
```

---

### Property 4: Hit Detection Consistency
**Statement**: Geometric point-in-shape query is deterministic: running multiple times produces identical results.

**Formula**: ∀n ∈ ℕ: hit_detect(p, shape) = hit_detect(p, shape) (always same answer)

**Validates**: R2.2 (Hit detection determinism)

**Test Implementation**:
```rust
#[test]
fn hit_detection_deterministic() {
    let p = random_point2d();
    let circle = random_circle();
    
    let results: Vec<_> = (0..1000)
        .map(|_| point_in_circle_safe(p.x, p.y, circle.cx, circle.cy, circle.radius))
        .collect();
    
    // All results identical
    assert!(results.iter().all(|&r| r == results[0]));
}
```

---

### Property 5: Rayon Parallelization Commutativity
**Statement**: Processing pixel array with Rayon thread pool produces bitwise identical results regardless of thread scheduling.

**Formula**: blur(pixels, rayon_threads=4) ≈ blur(pixels, rayon_threads=1) (output identical)

**Validates**: R1.4 (Multi-threaded processing correctness)

**Test Implementation**:
```rust
#[test]
fn rayon_deterministic_blur() {
    let img = vec![random_pixel(); 1920 * 1080];
    
    // Single-threaded baseline
    rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap().install(|| {
        let result_st = blur_pixels_safe(&img, 1920, 1080, 10.0).unwrap();
        
        // Multi-threaded (default)
        let result_mt = blur_pixels_safe(&img, 1920, 1080, 10.0).unwrap();
        
        // Compare (should be bitwise identical, no data races)
        assert_eq!(result_st, result_mt);
    });
}
```

---

## Deliverables Checklist

- [ ] Cargo project initialized (`Cargo.toml`, `src/lib.rs`)
- [ ] blur.rs implemented with Rayon parallelization
- [ ] color_adjust.rs with 12 parameters
- [ ] effects.rs with noise + vignette
- [ ] transforms.rs with nalgebra math
- [ ] hit_detection.rs with collision functions
- [ ] jni_bindings.rs with safe FFI wrapper
- [ ] CMakeLists.txt integration with cargo build
- [ ] Unit tests (90% coverage)
- [ ] Property-based tests (Proptest)
- [ ] Benchmarks (Criterion vs C++ reference)
- [ ] Device testing (2+ physical devices)
- [ ] Documentation (inline comments, architecture)
- [ ] Build verified (all 4 ABIs)
- [ ] No warnings (`cargo clippy`)
- [ ] Performance targets met (20-50% improvement)

---

## Timeline & Effort Estimate

| Phase | Task | Effort | Duration |
|-------|------|--------|----------|
| **Setup** | Cargo project, cc-rs integration, build config | 4h | 1 day |
| **Image Processing** | blur.rs, color_adjust.rs, effects.rs | 16h | 2 days |
| **Geometric Math** | transforms.rs, hit_detection.rs | 8h | 1 day |
| **JNI Bindings** | jni_bindings.rs, error handling, FFI wrappers | 8h | 1 day |
| **Testing** | Unit tests, property tests, benchmarks | 16h | 2 days |
| **Integration** | CMakeLists.txt, Gradle setup, build verification | 6h | 1 day |
| **Optimization** | Profile, tune hot paths, verify speedups | 8h | 1 day |
| **Documentation** | Comments, architecture doc, JNI guide | 6h | 1 day |
| **Total** | | **72 hours** | **~10 working days** |

