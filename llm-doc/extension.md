# axum-resumablejs — Extension

## Extension points

| Where | Member | Use |
|---|---|---|
| the paths | `Router::route(<path>, …)` for each handler | where the four routes are |
| the layers | `layer`, `route_layer` on the router of the application, or on one route | the routes behind them |
| a route | a handler of the application that calls the handler of the crate and works on its `Response` | other headers, another answer; the other routes stay |
| the service | `State<Arc<ResumableService>>` in a handler of the application, on the same router | a route the application adds |
| the options | `thumbnail_width`, `thumbnail_height`, `filetype_icon_alias` of `ResumableConfig` | the size of the thumbnails, the icons of the application |
| the storage | the options of the `FileProvider` | `@bltmp` local or S3, another temporary alias |
| the body limit | `DefaultBodyLimit::max(…)` on the upload route | chunks above 2 MiB |
| the refusals | a layer of the application (`axum::middleware::map_response`) | the body of a 400, a 403, a 404 |

A handler wrapped:

```rust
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

## Not extensible

| Element | Reason |
|---|---|
| the name of the part that carries the chunk | `file` (`FILE_PARAMETER`, `src/handlers.rs:31`), a private constant |
| the fields read | the four `resumable*` (`:105-107`, `:135-138`), `name` (`:61`, `:93`), `original` (`:91`) |
| the statuses | 200 or 204 for the test (`:116-117`), 200 for the upload (`:221`), 204 for the deletion (`:63`) |
| the state | `Arc<ResumableService>` (`:46`, `:59`, `:89`): the handlers are not generic, a type of the application in place of `ResumableService` is not taken |
| the framework | axum 0.8: `State`, `Request`, `Uri`, `Multipart`, `Query` (`:19-24`) |
| which file is an image or an SVG, the thumbnail, what a deletion refuses | `ResumableService` of `blackcube-resumablejs` |
| the branch of a preview, the icon of a file, the 403 of a refusal | private functions of the module: `preview` (`:226-242`), `filetype_icon` (`:266-278`), `is_refusal` (`:317-322`) |
