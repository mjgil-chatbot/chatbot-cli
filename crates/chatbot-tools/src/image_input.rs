use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInputOptions {
    pub path: String,
    pub max_width: Option<usize>,
    pub max_height: Option<usize>,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInputResult {
    pub success: bool,
    pub path: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub format: Option<String>,
    pub size_bytes: usize,
    pub error: Option<String>,
}

pub struct ImageInputTool {
    workspace_root: Option<PathBuf>,
    max_file_size: usize,
    allowed_formats: Vec<String>,
}

impl ImageInputTool {
    pub fn new() -> Self {
        Self {
            workspace_root: None,
            max_file_size: 20 * 1024 * 1024,
            allowed_formats: vec![
                "png".to_string(),
                "jpeg".to_string(),
                "jpg".to_string(),
                "gif".to_string(),
                "webp".to_string(),
                "bmp".to_string(),
            ],
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.workspace_root = Some(root.path.clone());
        }
        self
    }

    pub fn with_max_file_size(mut self, bytes: usize) -> Self {
        self.max_file_size = bytes;
        self
    }

    pub fn with_allowed_formats(mut self, formats: Vec<String>) -> Self {
        self.allowed_formats = formats;
        self
    }

    pub fn validate_image(&self, options: &ImageInputOptions) -> Result<ImageInputResult> {
        let path = PathBuf::from(&options.path);

        if let Some(ref root) = self.workspace_root {
            if !path.starts_with(root) {
                return Err(Error::OutsideWorkspace(path.to_string_lossy().to_string()));
            }
        }

        if !path.exists() {
            return Err(Error::PathNotFound(options.path.clone()));
        }

        let metadata = std::fs::metadata(&path)
            .map_err(|e| Error::IoError(format!("Failed to read file metadata: {}", e)))?;

        let size_bytes = metadata.len() as usize;
        if size_bytes > self.max_file_size {
            return Ok(ImageInputResult {
                success: false,
                path: options.path.clone(),
                width: None,
                height: None,
                format: None,
                size_bytes,
                error: Some(format!(
                    "Image file size {} bytes exceeds maximum allowed {} bytes",
                    size_bytes, self.max_file_size
                )),
            });
        }

        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();

        if !self.allowed_formats.contains(&extension) {
            return Ok(ImageInputResult {
                success: false,
                path: options.path.clone(),
                width: None,
                height: None,
                format: Some(extension.clone()),
                size_bytes,
                error: Some(format!(
                    "Image format '{}' is not supported. Allowed: {:?}",
                    extension, self.allowed_formats
                )),
            });
        }

        let (width, height) = self.get_image_dimensions(&path).unwrap_or((None, None));
        let format = Some(extension);

        Ok(ImageInputResult {
            success: true,
            path: options.path.clone(),
            width,
            height,
            format,
            size_bytes,
            error: None,
        })
    }

    fn get_image_dimensions(&self, path: &PathBuf) -> Option<(Option<u32>, Option<u32>)> {
        let data = std::fs::read(path).ok()?;

        if data.len() < 24 {
            return Some((None, None));
        }

        if data.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            return self.parse_png_dimensions(&data);
        } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return self.parse_jpeg_dimensions(&data);
        } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
            return self.parse_gif_dimensions(&data);
        } else if data.len() >= 12 && data[0..4] == [0x52, 0x49, 0x46, 0x46] {
            return self.parse_webp_dimensions(&data);
        }

        Some((None, None))
    }

    fn parse_png_dimensions(&self, data: &[u8]) -> Option<(Option<u32>, Option<u32>)> {
        if data.len() < 24 {
            return None;
        }
        let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        Some((Some(width), Some(height)))
    }

    fn parse_jpeg_dimensions(&self, data: &[u8]) -> Option<(Option<u32>, Option<u32>)> {
        let mut i = 0;
        while i < data.len() - 1 {
            if data[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = data[i + 1];
            if (marker == 0xC0 || marker == 0xC1 || marker == 0xC2) && i + 9 < data.len() {
                let height = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
                let width = u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32;
                return Some((Some(width), Some(height)));
            }
            if i + 3 < data.len() {
                let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
                i += 2 + len;
            } else {
                break;
            }
        }
        None
    }

    fn parse_gif_dimensions(&self, data: &[u8]) -> Option<(Option<u32>, Option<u32>)> {
        if data.len() < 10 {
            return None;
        }
        let width = u16::from_le_bytes([data[6], data[7]]) as u32;
        let height = u16::from_le_bytes([data[8], data[9]]) as u32;
        Some((Some(width), Some(height)))
    }

    fn parse_webp_dimensions(&self, data: &[u8]) -> Option<(Option<u32>, Option<u32>)> {
        if data.len() < 30 {
            return None;
        }
        if &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
            return None;
        }
        if &data[12..16] == b"VP8 " && data.len() >= 26 {
            let width = u16::from_le_bytes([data[26], data[27]]) & 0x3FFF;
            let height = u16::from_le_bytes([data[28], data[29]]) & 0x3FFF;
            return Some((Some(width as u32), Some(height as u32)));
        }
        None
    }
}

impl Default for ImageInputTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_workspace(root: &std::path::Path) -> WorkspaceInfo {
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_image_input_tool_new() {
        let tool = ImageInputTool::new();
        assert_eq!(tool.max_file_size, 20 * 1024 * 1024);
    }

    #[test]
    fn test_image_input_outside_workspace() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        let workspace_info = create_workspace(temp1.path());
        let tool = ImageInputTool::new().with_workspace(&workspace_info);

        let result = tool.validate_image(&ImageInputOptions {
            path: temp2.path().join("test.png").to_string_lossy().to_string(),
            max_width: None,
            max_height: None,
            format: None,
        });
        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_image_input_unsupported_format() {
        let temp = TempDir::new().unwrap();
        let tool =
            ImageInputTool::new().with_allowed_formats(vec!["png".to_string(), "jpeg".to_string()]);
        std::fs::write(temp.path().join("test.bmp"), b"not a real bmp").unwrap();
        let result = tool
            .validate_image(&ImageInputOptions {
                path: temp.path().join("test.bmp").to_string_lossy().to_string(),
                max_width: None,
                max_height: None,
                format: None,
            })
            .unwrap();
        assert!(!result.success);
    }

    #[test]
    fn test_image_input_max_file_size() {
        let temp = TempDir::new().unwrap();
        let tool = ImageInputTool::new().with_max_file_size(100);
        std::fs::write(temp.path().join("test.png"), vec![0u8; 200]).unwrap();
        let result = tool
            .validate_image(&ImageInputOptions {
                path: temp.path().join("test.png").to_string_lossy().to_string(),
                max_width: None,
                max_height: None,
                format: None,
            })
            .unwrap();
        assert!(!result.success);
    }
}
