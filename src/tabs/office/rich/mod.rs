//! Scribe's word processor: the rich document model, its page layout, the on-page editor and the file formats.
//! Lives inside the Scribe module (declared from scribe.rs with `#[path]`), so the separate module file carries it too.
pub mod doc; pub mod layout; pub mod editor; pub mod convert; pub mod docx;
