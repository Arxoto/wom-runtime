//! 库选择
//!
//! - percent_encoding - url 库的底层依赖，由 Servo 项目组维护

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

pub fn recommend_launcher_manifest() -> &'static str {
    include_str!("../recommend-launcher-manifest.txt")
}

/// 百分比编码（ URL 编码）
pub fn encode_percent(input: &str) -> String {
    utf8_percent_encode(input, NON_ALPHANUMERIC).to_string()
}

/// 百分比编码（ URL 编码）的解码
pub fn decode_percent(input: &str) -> Result<String, std::str::Utf8Error> {
    percent_decode_str(input)
        .decode_utf8()
        .map(|s| s.to_string())
}
