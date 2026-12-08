//! Geometric and mathematical operations (transforms, hit detection)

pub mod transforms;
pub mod hit_detection;
pub mod utils;

pub use transforms::{Matrix4x4, Vector3, Point2D, transform_3d_safe};
pub use hit_detection::{hit_detect_circle_safe, hit_detect_rect_safe};

#[cfg(test)]
mod tests;
