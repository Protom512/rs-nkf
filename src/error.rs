use thiserror::Error;

#[derive(Error, Debug)]
pub enum NkfError {
    #[error("I/O error: {0}")]
    // Changed from IoError to Io for brevity, consistent with std::io::ErrorKind
    Io(#[from] std::io::Error), // Allows easy conversion from std::io::Error using `?`
    // Add more specific errors as needed
    #[error("A generic application error occurred: {0}")]
    Generic(String),
    #[error("Invalid or unsupported encoding name: {0}")]
    InvalidEncodingName(String),
    #[error("Encoding/Decoding error: {0}")]
    Encoding(String),
    #[error("Failed to write to console in the current encoding ('{output_encoding}'): {original_error}. Consider using the -O <FILE> option to write to a file, or change your console's active code page (e.g., `chcp 932` for Shift_JIS).")]
    ConsoleWriteError {
        output_encoding: String,
        original_error: String,
    },
}
