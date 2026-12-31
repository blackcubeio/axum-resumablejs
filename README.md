# axum-resumablejs

[Resumable.js](https://github.com/23/resumable.js) uploads for axum: the three routes — a chunk tested and uploaded,
the preview of a file, a temporary file deleted — on the `ResumableService` of `blackcube-resumablejs`. The
application mounts them itself, where it wants and behind the layers it wants. The Rust port of the `Handlers` of
`blackcube/resumable`: the same answers, status and headers — measured against the PHP.

Its client side is **`@blackcube/aurelia-bridge-resumablejs`** (the `blak-upload` attribute).

Documentation: [docs/](https://github.com/blackcubeio/axum-resumablejs/blob/main/docs/index.md) for developers,
[llm-doc/](https://github.com/blackcubeio/axum-resumablejs/blob/main/llm-doc/index.md) for LLMs — both shipped in the
crate as well.

## Installation

```toml
[dependencies]
axum-resumablejs = "1.0"
blackcube-fileprovider = "1.2"
blackcube-resumablejs = "2.0"
```

It works with `axum` `0.8`.

## Usage

The service is the one of `blackcube-resumablejs`, built on a `FileProvider` that has a temporary store (`@bltmp`);
each handler takes one route, any path:

```rust
use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get};
use axum_resumablejs::{resumable_delete_handler, resumable_preview_handler, resumable_upload_handler};
use blackcube_resumablejs::{ResumableConfig, ResumableService};

let service = ResumableService::new(provider, ResumableConfig::default());
let router = Router::new()
    .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
    .route("/upload/preview", get(resumable_preview_handler))
    .route("/upload/delete", delete(resumable_delete_handler))
    .with_state(Arc::new(service));
```

The state is an `Arc<ResumableService>`, or the state of the application when it gives one (`FromRef`).

| Handler | Request | Answer |
|---|---|---|
| `resumable_upload_handler` | `GET` with `resumableIdentifier`, `resumableFilename`, `resumableChunkNumber`: is this chunk already there? | `200` present, `204` absent, `400` missing parameter |
| | any other method, multipart: the `resumable*` fields of Resumable.js and the chunk as `file` | JSON `{"complete": bool, "finalFilename": string\|null}`; `finalFilename` is set once the last chunk is in and the file is assembled; `400` when a field or the chunk is missing, or when the body is not a multipart one |
| `resumable_preview_handler` | `GET ?name=@bltmp/<file>`, with `original=1` for an image as it is stored | `200` and the preview, `inline`; `404` when the file does not exist; `400` without `name` |
| `resumable_delete_handler` | `DELETE ?name=@bltmp/<file>` | `204`, the file being there or not; `403` for anything outside the temporary store or a path traversal; `400` without `name` |

A chunk is read in memory before it is saved. axum limits a body to 2 MiB (`DefaultBodyLimit`): an application that
sets chunks larger than that raises the limit on the upload route.

## Preview

The file is named as the upload names it — `@bltmp/<finalFilename>` — or under any other alias of the file provider:
the route also previews a file the application has moved to its storage.

| File | Answer |
|---|---|
| an SVG (`is_svg()`) | the file as it is, `Content-Type: image/svg+xml`, `Content-Disposition: inline; filename="<name>"` |
| an image (`is_image()`) | a thumbnail of the size of the configuration (`thumbnail_width` × `thumbnail_height`, 200 × 200 by default) in the format of the image; the image as it is stored with `original=1`; `Content-Type` of the stored file, `Content-Disposition: inline; filename="<name>"` |
| any other file that exists | the icon of its extension, a PNG: `Content-Type: image/png`, `Content-Disposition: inline; filename="icon.png"`, `Content-Length` |

`original` asks for the stored image with `1`, and with nothing else: `true`, `01` or `yes` answer the thumbnail.

The icons are the ones of `blackcube-fileprovider` (`CacheFile::filetype_icon()`), in the build. An application that
has its own tells their folder in the configuration, written with its last `/`:

```rust
let config = ResumableConfig {
    filetype_icon_alias: Some("/var/app/resources/filetypes/".to_string()),
    ..ResumableConfig::default()
};
```

The icon is then `<extension>.png` of that folder, the extension in lower case; its `file.png` when the extension has
none; and the icon of the file provider when the folder has neither.

## What it answers

What the handlers of the PHP were measured to answer:

- The upload cleans the filename before the service stores it (`ResumableConfig::clean_filename()`): `my photo
  (1).jpg` is `my_photo_1_.jpg`, and `finalFilename` is the clean name.
- A chunk already there is not written again: the first content sent wins.
- A chunk number and a total are cast as `(int)` casts them: `1abc` is 1, `abc` is 0.
- The deletion answers `204` for a file already gone, and for a directory, which is not deleted.
- The preview answers `404` for a name no alias of the file provider answers to, for a name without an alias and for
  a directory.
- The name of a previewed file comes as it is in `Content-Disposition`, not encoded: `été.jpg` is `filename="été.jpg"`.
- A file without an extension, or with one that has no icon, gets the icon of `file`.

## From the PHP to Rust

- The PHP lets the errors of the file provider through to the error handler of the application; a handler answers
  `500` and writes the error in the log (`tracing`). So does the preview of a file named as an image that is not one,
  and of a stored file whose name a header cannot carry (a control character). The deletion refused is logged as a
  warning, as the PHP logs it.
- Where the folder of the icons of the application has neither the icon of the extension nor `file.png`, the PHP
  answers `404`; the answer is the icon of the file provider here.
- The folder of the icons is a folder of the disk, read as it is written; the PHP resolves an alias of Yii
  (`filetypeIconAlias`).
- The PHP routes `GET` and `POST` to the upload action, which takes any method that is not `GET` as an upload; here
  the methods are the ones the application routes to the handler.
- An answer without a content tells its length (`Content-Length: 0`): the `Router` of axum adds it.

## Related packages

| Package | |
|---|---|
| [`blackcube/resumable`](https://packagist.org/packages/blackcube/resumable) ([GitHub](https://github.com/blackcubeio/resumable)) | the three actions for a Yii3 application — the reference of this crate |
| [`blackcube-resumablejs`](https://crates.io/crates/blackcube-resumablejs) ([GitHub](https://github.com/blackcubeio/rust-resumable)) | the service behind the routes: the chunks, their assembly, the deletion, the preview |
| [`blackcube-fileprovider`](https://crates.io/crates/blackcube-fileprovider) ([GitHub](https://github.com/blackcubeio/rust-fileprovider)) | the filesystems under aliases, the thumbnails, the file type icons |
| [`@blackcube/nestjs-resumablejs`](https://www.npmjs.com/package/@blackcube/nestjs-resumablejs) ([GitHub](https://github.com/blackcubeio/nestjs-resumablejs)) | the same routes for a NestJS application |
| [`@blackcube/aurelia-bridge-resumablejs`](https://www.npmjs.com/package/@blackcube/aurelia-bridge-resumablejs) ([GitHub](https://github.com/blackcubeio/aurelia-bridge-resumablejs)) | the client, Aurelia 2 |

## Tests

```bash
cargo test
```

The functional Cests of `blackcube/resumable` — upload (8 cases), delete (8), preview (10) and complete flows (5) —
asked to the three handlers on a real axum `Router`, and what the PHP measured, in `tests/support`:

| Measurement | |
|---|---|
| `php-resumable.json` | 24 chunk numbers to cast, 59 answers of the upload and of the deletion |
| `php-resumable-preview.json` | 97 answers of the preview over 22 stored files and six configurations: the status, the headers, the content as it is stored or the format and the size of its thumbnail |

No mock. Where a Cest draws an image with GD, the image is one the PHP drew for the measurement. What these
measurements hold of the service is played in `blackcube-resumablejs`.

`FILESYSTEM_TYPE` is the one of the PHP. With `local`, the default, the temporary store of the Cests is a folder of
the disk (`FILESYSTEM_LOCAL_PATH`, see `.env.example`; the temporary folder of the build otherwise). With `s3` — and
the `FILESYSTEM_S3_*` of `.env.example` — it is a real bucket, each test under a prefix of its own, emptied when it
ends. The measurements were taken on local filesystems: their cases are played on local ones in both modes.

## License

BSD-3-Clause, see [LICENSE.md](LICENSE.md).
