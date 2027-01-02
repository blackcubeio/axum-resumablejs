# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

- The description of the crate says first what it does (`Cargo.toml`).

## [1.0.1] - 2026-12-31

- Documentation: `docs/` for developers and `llm-doc/` for LLMs, shipped in the crate.

## [1.0.0] - 2026-12-24

Initial release.

- Routes: the `Handlers` of `blackcube/resumable` for an axum 0.8 application, on the `ResumableService` of
  `blackcube-resumablejs` 2.0 — the application mounts them itself, the state being an `Arc<ResumableService>`.
  - `resumable_upload_handler`: the test of a chunk (`GET`: `200`, `204`, `400`) and the upload of a chunk
    (multipart, the chunk as `file`: `{"complete": bool, "finalFilename": string|null}`, `400`).
  - `resumable_delete_handler`: the deletion of a file of the temporary store (`204`, `403`, `400`).
  - `resumable_preview_handler`: the preview of a file (`200`, `404`, `400`) — an SVG as it is under
    `image/svg+xml`, the thumbnail of an image or the image itself with `original=1`, the icon of the type of any
    other file.
- The two first handlers come from `blackcube-resumablejs` 1.0, where they were behind the feature `axum`: they are
  unchanged.
- File type icons: the ones of `blackcube-fileprovider` 1.2 (`CacheFile::filetype_icon()`), or the ones of the folder
  the application tells (`filetype_icon_alias`), with the ones of the file provider where that folder has none — the
  PHP answers `404` there.
- An error of the file provider is a `500`, written in the log (`tracing`).
- Tested with the functional Cests of `blackcube/resumable` (upload, delete, preview, complete flows) on a real axum
  `Router`, and against what the PHP measured in `tests/support`: 24 chunk numbers to cast, 59 answers of the upload
  and of the deletion, 97 answers of the preview.
