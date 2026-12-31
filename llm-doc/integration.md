# axum-resumablejs — Integration

## Split

- Crate: the three handlers (`resumable_upload_handler`, `resumable_preview_handler`, `resumable_delete_handler`). No
  route mounted, no service built, no global state.
- `blackcube-resumablejs`: `ResumableService` — the chunks, the assembly, the preview, the deletion —,
  `ResumableConfig` and its `clean_filename`, `ResumableError`.
- `blackcube-fileprovider`: the temporary system (`@bltmp`), local or S3 (feature `s3`); the thumbnails (feature
  `image`); the file type icons (`CacheFile::filetype_icon`).
- `blackcube-php-compat`: `php_integer`, the `(int)` of the PHP on the two numbers of a chunk.
- Application: builds its `FileProvider` and its `ResumableService`; gives the service to its router in an `Arc`;
  routes the three handlers under its paths and behind its layers; raises the body limit of the upload route above
  its chunks; moves the files it keeps out of `@bltmp`.

## Installation

```toml
[dependencies]
axum-resumablejs = "1.0"
blackcube-fileprovider = "1.2"
blackcube-resumablejs = "2.0"
```

Dependencies (`Cargo.toml:16-30`): `axum` 0.8 with `multipart` and `query` (the extractors `Multipart` and `Query`),
`blackcube-resumablejs` 2.0, `blackcube-fileprovider` 1.2, `blackcube-php-compat` 1.1, `serde_json` 1, `tokio` 1,
`tokio-util` 0.7, `tracing` 0.1. Thumbnails: the feature `image` of `blackcube-fileprovider`, a default one the crate
leaves on. S3: `blackcube-fileprovider = { version = "1.2", features = ["s3"] }` in the application.

## What the application writes

```rust
let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        ("@blfs".to_string(), FilesystemConfig::Local { path: "/var/app/files".to_string() }),
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/var/app/runtime".to_string() }),
    ],
    ..FileProviderOptions::default()
})?;
let service = Arc::new(ResumableService::new(provider, ResumableConfig::default()));

let router = Router::new()
    .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
    .route("/upload/preview", get(resumable_preview_handler))
    .route("/upload/delete", delete(resumable_delete_handler))
    .route_layer(middleware::from_fn(session_guard))
    .with_state(service);
```

| Element | Note |
|---|---|
| the `FileProvider` | with the temporary alias among its filesystems; the first argument of `ResumableService::new` |
| the state | the `Arc<ResumableService>` given to `with_state`, or a state of the application with `impl FromRef<AppState> for Arc<ResumableService>` |
| the routes | `Router::route(<path>, …)`: `get(…).post(…)` of the upload handler, `get(…)` of the preview handler, `delete(…)` of the delete handler |
| the layers | `route_layer` on that router: the four routes |
| the body limit | `DefaultBodyLimit::max(…)` on the upload route when a chunk and its fields weigh more than 2 MiB |
| the move | `move_file("@bltmp/<name>", …, FileConfig::default())` of the `FileProvider` (trait `Filesystem`) when the form is posted |

## Client: `@blackcube/aurelia-bridge-resumablejs`

For the routes above:

| Option | Value |
|---|---|
| `endpoint` | `/upload` |
| `preview-endpoint` | `/upload/preview?name=__name__` — the bridge replaces `__name__` by `encodeURIComponent('@bltmp/<name>')` and appends `&original=1` on the link of a file |
| `delete-endpoint` | `/upload/delete?name=__name__` |

The requests of the preview are the browser's (`<img>`, link, `fetch` of an SVG): no header of the client. A layer
that reads `Authorization` refuses them.

## Differences with the PHP

| `blackcube/resumable` | Here | Where |
|---|---|---|
| an exception reaches the error handler of the application | 500 without a body, the error in the log (`src/handlers.rs:325-329`) | this crate |
| 404 for a file without an icon in the folder of the application | the icon of `blackcube-fileprovider` (`:277`) | this crate |
| an answer without a content has no header | `Content-Length: 0` | the `Router` of axum |

The rest is the PHP: the statuses, the JSON of the upload and its content type (`application/json; charset=UTF-8`), a
refusal without a body, any method that is not `GET` taken as an upload, the chunks left in the storage
(`<name>.part0` for a chunk number that is no number), what a deletion deletes (a file of a sub-folder included) and
refuses.

## Build

| Command (`.gitlab-ci.yml`) | Does |
|---|---|
| `cargo fmt --check` | the format of `rustfmt.toml`: edition 2024, 120 columns |
| `cargo clippy --all-features --all-targets -- -D warnings` | the lints; `bool_comparison` is allowed (`Cargo.toml:42-44`) |
| `cargo test --all-features` | the tests below, on local folders: `FILESYSTEM_TYPE` is not set |

The package holds `src/**`, `tests/*.rs`, `tests/support/**`, `README.md`, `CHANGELOG.md` and `LICENSE.md`
(`Cargo.toml:14`).

## Tests

`tests/`, six files on `tests/support/mod.rs`: the three handlers routed on a real axum `Router` (`TestApp`,
`:403-424`) and asked with `tower::ServiceExt::oneshot` (`:489-503`), on a `FileProvider` whose `@bltmp` and `@blfs`
are two folders of the test (`:122-129`) under the temporary folder of the build, or under `FILESYSTEM_LOCAL_PATH`
(`:69-78`), removed when the test ends (`:180-198`). No mock. 35 tests; on 2026-12-31: 35 passed.

| Reference | Cases |
|---|---|
| the Cests of `blackcube/resumable` | 31 tests: `ResumableUploadCest` 8, `ResumableDeleteCest` 8, `ResumablePreviewCest` 10, `ResumableFlowCest` 5 |
| `tests/support/php-resumable.json` (24 integers to cast; 59 entries: 47 answers, 11 states of the storage, 1 error) | 3 tests: the cast, the upload, the deletion; the 2 uploads by `PUT` and `DELETE` are asked too |
| `tests/support/php-resumable-preview.json` (97 answers of `ResumablePreviewHandler`, 22 stored files, 6 configurations; PHP 8.5, GD 2.3.3) | 1 test |

Compared: the status of every answer; the content type and the body of an answer of the upload and of the deletion
(`tests/requests_measures.rs:17-26`); every header of a preview, the `Content-Length: 0` of the `Router` aside
(`tests/preview_measures.rs:132-145`), a content as it is stored and an icon byte for byte (length and SHA-1), a
thumbnail by its format and its size (`:168-208`); the files left in the temporary storage after the uploads, and
whether a file is still there after its deletion. A measurement is never edited: where the answer is not the one of
the PHP — the table above — the test asserts the difference (`:265-275`, `tests/requests_measures.rs:293-304`).

`FILESYSTEM_TYPE` (`.env`, read by `dotenvy`; `local` without it, `tests/support/mod.rs:58-60`): with `s3`, the
provider of the Cests is built on a real bucket, each test under a prefix of its own (`:103-107`), emptied when the
test ends (`:214-234`). The measurements were taken on local filesystems: their cases stay on local folders
(`:132-145`). Where a Cest draws an image with GD, the image is one the PHP drew for the measurement of the preview
(`:271-275`).
