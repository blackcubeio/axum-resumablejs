# Installation

## Cargo

```toml
[dependencies]
axum-resumablejs = "1.0"
blackcube-fileprovider = "1.2"
blackcube-resumablejs = "2.0"
```

Depends on `axum` `0.8` with its features `multipart` and `query`, `blackcube-resumablejs` `2.0`,
`blackcube-fileprovider` `1.2` and `blackcube-php-compat` `1.1`. The chunk of an upload is a multipart part, read by
the `Multipart` extractor of axum.

The thumbnails of the preview are made by `blackcube-fileprovider`, with its feature `image`: a default one, and this
crate leaves it on. A temporary storage on S3 takes its feature `s3`:

```toml
blackcube-fileprovider = { version = "1.2", features = ["s3"] }
```

Without it the filesystems the `FileProvider` builds are local folders.

```rust
use axum_resumablejs::{resumable_delete_handler, resumable_preview_handler, resumable_upload_handler};
```

One entry point, the root of the crate: the three handlers. `ResumableService`, `ResumableConfig` and `FileProvider`
are imported from their own crates.

## The state

The crate has no module and builds no service: the application builds one `ResumableService` (the struct of
`blackcube-resumablejs`) on its `FileProvider`, and gives it to its router in an `Arc`.

```rust
use std::sync::Arc;

use blackcube_fileprovider::{FileProvider, FileProviderOptions, FilesystemConfig};
use blackcube_resumablejs::{ResumableConfig, ResumableService};

let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        ("@blfs".to_string(), FilesystemConfig::Local { path: "/var/app/files".to_string() }),
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/var/app/runtime".to_string() }),
    ],
    ..FileProviderOptions::default()
})?;
let service = Arc::new(ResumableService::new(provider, ResumableConfig::default()));
```

When the service is a part of the state of the application:

```rust
use axum::extract::FromRef;

#[derive(Clone)]
struct AppState {
    resumable_service: Arc<ResumableService>,
}

impl FromRef<AppState> for Arc<ResumableService> {
    fn from_ref(state: &AppState) -> Arc<ResumableService> {
        state.resumable_service.clone()
    }
}

let state = AppState {
    resumable_service: Arc::new(ResumableService::new(
        provider,
        ResumableConfig {
            thumbnail_width: 320,
            thumbnail_height: 240,
            ..ResumableConfig::default()
        },
    )),
};
```

## Options

| Option | Default | Role |
|---|---|---|
| `file_provider` | required | the `FileProvider` of the application, with a temporary system (`@bltmp`) among its filesystems |
| `thumbnail_width` | `200` | the width of the box an image covers, in pixels |
| `thumbnail_height` | `200` | its height |
| `filetype_icon_alias` | `None`: the icons of `blackcube-fileprovider` | the folder of the file type icons of the application, a folder of the disk written with its last `/`: `<extension>.png`, `file.png` for the others |

`file_provider` is the first argument of `ResumableService::new`; the three others are fields of its second one,
`ResumableConfig`. `ResumableConfig` also carries `chunk_size`, the size the client is told to cut a file in, and
three endpoints (`upload_endpoint`, `preview_endpoint`, `delete_endpoint`), the routes the application mounts: the
handlers read none of them, the application reads them back where it renders the upload field.

## The handlers

The application routes the three handlers under its paths and behind its layers; nothing is mounted for it:

```rust
use axum::Router;
use axum::middleware;
use axum::routing::{delete, get};
use axum_resumablejs::{resumable_delete_handler, resumable_preview_handler, resumable_upload_handler};

let router = Router::new()
    .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
    .route("/upload/preview", get(resumable_preview_handler))
    .route("/upload/delete", delete(resumable_delete_handler))
    .route_layer(middleware::from_fn(session_guard))
    .with_state(service);
```

`session_guard` is a middleware of the application; `with_state` takes the `Arc<ResumableService>`, or the `AppState`
above. What each route receives and answers: [routes.md](routes.md).

A chunk is read in memory before it is saved, and axum limits a body to 2 MiB (`DefaultBodyLimit`): an application
whose chunks are larger raises the limit on the upload route.

```rust
use axum::extract::DefaultBodyLimit;

let router = Router::new()
    .route(
        "/upload",
        get(resumable_upload_handler)
            .post(resumable_upload_handler)
            .layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
    )
    .with_state(service);
```

## The client

With `@blackcube/aurelia-bridge-resumablejs` on the page, for the routes above:

| Option of `blak-upload` | Value |
|---|---|
| `endpoint` | `/upload` |
| `preview-endpoint` | `/upload/preview?name=__name__` |
| `delete-endpoint` | `/upload/delete?name=__name__` |

`__name__` is replaced by the URL-encoded full name of the file (`%40bltmp%2Fcv.pdf`); the link of a file adds
`&original=1` to its preview.

The requests of the preview are the browser's — the source of an `<img>`, the link of a file, the `fetch` of an SVG:
they carry the cookies of the page, not the headers the client sets on the upload and on the deletion
(`Authorization`…). A layer that reads such a header refuses them: see [routes.md](routes.md), Layers.

## Verifying the installation

A file dropped on the page ends in the folder of `@bltmp` under its clean name, the folder of its chunks gone; the
value of the field reads `@bltmp/<name>`, and the list shows its thumbnail — or the icon of its type.

## Tests

```bash
cargo test
```

The tests need no database, no network and no environment variable: the three handlers are routed on a real axum
`Router`, on a `FileProvider` of local folders under the temporary folder of the build, and asked request by request
(`tower::ServiceExt::oneshot`). 35 tests.

With `FILESYSTEM_TYPE=s3` in a `.env` at the root (not committed, see `.env.example`), the tests of the Cests run on a
real bucket, each test under a prefix of its own, emptied when it ends. The measurements were taken on local
filesystems: their cases are played on local ones in both modes.

| Reference | Cases |
|---|---|
| the Cests of `blackcube/resumable` (`tests/Functional/`) | `ResumableUploadCest` 8, `ResumableDeleteCest` 8, `ResumablePreviewCest` 10, `ResumableFlowCest` 5 |
| `tests/support/php-resumable.json`, measured on its upload and delete handlers | 24 chunk numbers to cast; 59 entries — 47 answers, 11 states of the storage, 1 error raised —, all asked again |
| `tests/support/php-resumable-preview.json`, measured on its preview handler, PHP 8.5 and GD 2.3.3 | 97 answers over 22 stored files and six configurations |

A measurement is never edited to make a test pass: where an answer is not the one of the PHP, the test says which
and why, and [routes.md](routes.md) lists it.
