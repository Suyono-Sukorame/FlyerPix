//! FlyerPix Rust Engine
//!
//! High-performance image processing and geometric math library for Android.
//! Provides Gaussian blur, color adjustments, effects, and 3D transforms with auto-vectorization.

pub mod error;
pub mod image_processing;
pub mod geometric_math;
pub mod jni_bindings;

// Re-export commonly used types
pub use error::{ImageProcessingError, GeometricError};
pub use image_processing::{blur_pixels_safe, color_adjust_safe, effects_safe};
pub use geometric_math::{
    Matrix4x4, Vector3, Point2D,
    transform_3d_safe, hit_detect_circle_safe, hit_detect_rect_safe,
};
