# Routes

The three handlers of the crate, on the four routes the application mounts — `/upload`, `/upload/preview` and
`/upload/delete` in the examples. Each one calls the `ResumableService` of `blackcube-resumablejs`.

| Route | Handler | Service |
|---|---|---|
| `GET /upload` | `resumable_upload_handler` | `chunk_exists` |
| `POST /upload` | `resumable_upload_handler` | `chunk_exists`, `save_chunk`, `is_complete`, `assemble` |
| `GET /upload/preview` | `resumable_preview_handler` | `is_svg`, `is_image`, `get_preview`, `file_exists` |
| `DELETE /upload/delete` | `resumable_delete_handler` | `delete_tmp_file` |

## Test a chunk — `GET /upload`

Resumable.js asks whether a chunk is already there before sending it.

| | |
|---|---|
| Receives | the query: `resumableIdentifier`, `resumableFilename`, `resumableChunkNumber` — the other `resumable*` fields are ignored |
| Answers | `200` when the chunk is there — Resumable.js skips it —, `204` when it is not — Resumable.js sends it; no body |
| Refuses | `400` when one of the three fields is missing, or sent as a list (`resumableIdentifier[]=…`) |

An empty identifier or an empty filename is not refused: no chunk answers to it, `204`.

## Upload a chunk — `POST /upload`

| | |
|---|---|
| Receives | a multipart body: `resumableIdentifier`, `resumableFilename`, `resumableChunkNumber`, `resumableTotalChunks`, and the chunk as the file `file` |
| Answers | `200` and the JSON `{"complete":false,"finalFilename":null}`; with the last chunk, `{"complete":true,"finalFilename":"<clean name>"}` — the file is assembled in `@bltmp/<clean name>`, its chunks deleted |
| Refuses | `400` when one of the four fields or the chunk is missing, and when the body is not a multipart one |

- The name is cleaned: `../../../etc/passwd` is stored as `etc_passwd`, `my photo (1).jpg` as `my_photo_1_.jpg`.
- A chunk received twice keeps its first copy.
- The chunk is read in memory by the `Multipart` extractor of axum before it is saved: a body over the limit of axum
  (`DefaultBodyLimit`, 2 MiB unless the application raises it) is refused, `413`.
- The handler takes any method that is not `GET` as an upload: the methods are the ones the application routes to
  it.

## Preview a file — `GET /upload/preview?name=…`

| | |
|---|---|
| Receives | the query: `name`, the full name of a stored file — `@bltmp/<name>`, or any other alias of the `FileProvider` —, and `original` |
| Answers | `200` and the content, `Content-Type`, `Content-Disposition: inline; filename="<name>"` |
| Refuses | `400` without `name`; `404` when the file does not exist |

| File | Content | `Content-Type` |
|---|---|---|
| `svg` | the file as it is | `image/svg+xml` |
| `png`, `jpg`, `jpeg`, `gif`, `webp`, `avif` | a thumbnail of the size of the configuration; the image as it is stored with `original=1` | the type of the stored file |
| any other file that exists | the icon of its extension, named `icon.png`, with its `Content-Length` | `image/png` |

- The name of the file is written in the header as the PHP writes it, in UTF-8 and without encoding:
  `filename="été.jpg"`.
- An image whose content is not one (a text named `fake.png`) cannot be resized: `500`; with `original=1` it is
  answered as it is stored.
- The thumbnails are made by the image driver of `blackcube-fileprovider`, which renders JPEG, PNG, GIF and WebP: an
  `avif` is answered as it is stored.

## Delete a temporary file — `DELETE /upload/delete?name=…`

| | |
|---|---|
| Receives | the query: `name`, the full name of the file, `@bltmp/<name>` |
| Answers | `204`, the file being there or not — a file of a sub-folder of the temporary storage is deleted too |
| Refuses | `400` without `name`; `403` for a name that does not start with `@bltmp/` — another alias (`@blfs/…`), no alias, `@bltmp` alone — and for a path that climbs out of the storage (`@bltmp/../…`) |

## Layers

A layer the application sets on the router that mounts the handlers (`route_layer`) applies to the four routes: a
request the layer refuses reaches none of them.

The preview is asked by the browser itself — the source of an `<img>`, a link —, without the headers a client sets on
its own requests: a layer that reads `Authorization` refuses it. Such an application guards the preview by what the
browser sends (a cookie), or routes the preview outside that layer.

## Mounting a route another way

A handler is a public function: the application routes it under the path it wants, or calls it from a handler of its
own and works on the answer; the other routes stay as they are:

```rust
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderValue, StatusCode, Uri};
use axum::response::Response;
use axum::routing::{delete, get};
use axum_resumablejs::{resumable_delete_handler, resumable_preview_handler, resumable_upload_handler};
use blackcube_resumablejs::ResumableService;

/// The preview at `GET /upload/thumbnail?name=…`, kept an hour by the browser; `/upload/preview` is no route.
async fn thumbnail(state: State<Arc<ResumableService>>, uri: Uri) -> Response {
    let mut response = resumable_preview_handler(state, uri).await;

    if response.status() == StatusCode::OK {
        response
            .headers_mut()
            .insert(CACHE_CONTROL, HeaderValue::from_static("private, max-age=3600"));
    }

    response
}

let router = Router::new()
    .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
    .route("/upload/thumbnail", get(thumbnail))
    .route("/upload/delete", delete(resumable_delete_handler))
    .with_state(service);
```

## Errors

| Case | Log (`tracing`) | Status |
|---|---|---|
| a field, the chunk or `name` missing | none | 400 |
| the file to preview does not exist | none | 404 |
| the file to delete is not in the temporary storage, or its path climbs out of it | a warning, `Temporary file deletion refused`, with the name of the file and the message of the error | 403 |
| a multipart body that cannot be read to its end | none | the status of the error of axum: 413 over the body limit |
| anything else the service or the `FileProvider` refuses | an error, `Resumable upload failed`, with the name of the error and its message | 500 |
| a stored file whose name a header cannot carry (a control character) | an error, `Resumable preview failed: its name is no header value` | 500 |

No answer of this table has a body.

## Differences with the PHP

Measured against the handlers of `blackcube/resumable` (see [installation.md](installation.md), Tests).

| `blackcube/resumable` | Here |
|---|---|
| an exception goes to the error handler of the application (a text named as an image, a name cleaned to nothing) | `500` without a body, the error in the log |
| `404` for a file without an icon in the folder of the icons of the application | the icon of `blackcube-fileprovider` |
| an answer without a content has no header | `Content-Length: 0`, by the `Router` of axum |

Every other request of the measurement is answered as the PHP answers it, the chunks left in the temporary storage and
the files a deletion removes included — and the uploads by another method than `POST`: any method that is not `GET`
uploads a chunk, as in the PHP.
