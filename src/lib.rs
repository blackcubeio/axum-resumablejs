//! RESUMABLE FOR AXUM — the `Handlers` of `blackcube/resumable`: the three routes of Resumable.js uploads, for an axum
//! application that mounts them itself, on the
//! [`ResumableService`](blackcube_resumablejs::ResumableService) of `blackcube-resumablejs`.
//!   - [`resumable_upload_handler`], the test of a chunk (`GET`) and the upload of a chunk;
//!   - [`resumable_preview_handler`], the preview of a file: an SVG as it is, the thumbnail of an image or the image
//!     itself, the icon of the type of any other file;
//!   - [`resumable_delete_handler`], the deletion of a file of the temporary store.
//!
//! The state of the routes is an `Arc<ResumableService>`. The answers are the ones of the PHP, status and headers.

mod handlers;

pub use handlers::{resumable_delete_handler, resumable_preview_handler, resumable_upload_handler};
