//! Error types for image processing and geometric operations

use std::fmt;

/// Image processing operation errors
#[derive(Debug, Clone)]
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

impl fmt::Display for ImageProcessingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimensions { width, height, actual } => {
                write!(f, "Invalid dimensions: {}x{} but got array size {}", width, height, actual)
            }
            Self::InvalidRadius { value } => {
                write!(f, "Invalid radius: {}", value)
            }
            Self::AllocError => {
                write!(f, "Memory allocation failed")
            }
            Self::OutOfMemory => {
                write!(f, "Out of memory")
            }
            Self::JniError(msg) => {
                write!(f, "JNI error: {}", msg)
            }
        }
    }
}

impl std::error::Error for ImageProcessingError {}

/// Geometric operation errors
#[derive(Debug, Clone)]
pub enum GeometricError {
    /// Matrix is singular (non-invertible)
    SingularMatrix,
    
    /// Invalid vector dimensions
    InvalidDimensions,
    
    /// Invalid geometry (e.g., negative radius)
    InvalidGeometry(String),
}

impl fmt::Display for GeometricError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SingularMatrix => write!(f, "Matrix is singular"),
            Self::InvalidDimensions => write!(f, "Invalid geometry dimensions"),
            Self::InvalidGeometry(msg) => write!(f, "Invalid geometry: {}", msg),
        }
    }
}

impl std::error::Error for GeometricError {}
