//! 本地电子书格式解析：TXT / HTML / EPUB / MOBI / AZW3。
pub mod epub;
pub mod image;
pub mod mobi;
pub mod txt;

pub use legado_ipc::local_book::Chapter;
