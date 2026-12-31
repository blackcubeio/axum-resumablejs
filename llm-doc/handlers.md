# axum-resumablejs — Handlers

File: `src/handlers.rs`, a private module whose three functions the root re-exports (`src/lib.rs:11-13`). Public
`async fn`, not generic, answering a `Response`; first argument `State(service): State<Arc<ResumableService>>`
(`src/handlers.rs:46`, `:59`, `:89`). `<path>` is the path the application routes the upload handler under.

## Routes

| Route | Handler | Extractors | Ref |
|---|---|---|---|
| `GET <path>` | `resumable_upload_handler(State(service), request)` | `State<Arc<ResumableService>>`, `Request` | `:46-54`, `:103-125` |
| `POST <path>` | `resumable_upload_handler(State(service), request)` | the same; the body through `Multipart::from_request` | `:46-54`, `:127-162` |
| `GET <path>/preview` | `resumable_preview_handler(State(service), uri)` | `State<Arc<ResumableService>>`, `Uri` | `:89-101` |
| `DELETE <path>/delete` | `resumable_delete_handler(State(service), uri)` | `State<Arc<ResumableService>>`, `Uri` | `:59-75` |

The upload handler tells the test from the upload by the method of the request (`:47`): `GET` is the test, any other
method the application routes to it is an upload — `HEAD` included, which `get(…)` of axum routes too.

The names of the fields and of the part are private to the module: `FILE_PARAMETER` (`file`, `:31`), the four
`resumable<Name>` built by `resumable_param` (`:312-314`), `name` (`:61`, `:93`), `original` and its `1` (`:91`);
with them `SVG_MIME_TYPE` (`image/svg+xml`, `:34`) and `DEFAULT_ICON` (`file`, `:37`). The crate names no path.

## What each route reads

| Route | Reads | Refuses (400) | Ref |
|---|---|---|---|
| test | the query, as a map of strings | `resumableIdentifier`, `resumableFilename` or `resumableChunkNumber` not a parameter of the query | `:104-109`, `:121` |
| upload | the parts of the multipart body, the chunk in memory | a body that is not a multipart one; one of the four `resumable*` fields missing, or no part `file` with a filename | `:128-130`, `:134-141`, `:158` |
| preview | `name`, `original` of the query | `name` missing, or empty | `:91-93`, `:99` |
| delete | `name` of the query | `name` missing, or empty | `:61`, `:71` |

`query_params(uri)` (`:305-309`) reads the query as a `HashMap<String, String>`; a query that cannot be read gives no
parameter. `resumable_param(params, name)` (`:312-314`) reads `resumable<name>`: `None` when the field is missing — or
sent as a list, `resumableIdentifier[]` being another name. An empty string is a string: `resumableIdentifier=` is not
refused.

`read_parts(multipart)` (`:192-211`) sorts the parts of the body as PHP sorts them: a part without a filename is a
field, the last of a name wins (`:205-207`); a part with a filename is read whole (`:200`) and kept as the chunk when
its name is `file` (`:202-204`). A part `file` without a filename is a field, not the chunk.

The fields are checked by the handlers themselves, without a validation type. `resumableFilename` goes through
`ResumableConfig::clean_filename` before the service is called (`:110`, `:142`); `resumableChunkNumber` and
`resumableTotalChunks` through `php_integer` of `blackcube-php-compat` (`:113`, `:147-148`), the `(int)` of the PHP:
`1abc` is 1, `abc` is 0. The other fields Resumable.js sends (`resumableChunkSize`, `resumableTotalSize`…) are not
read: an upload without `resumableChunkSize` is answered as with it (`tests/requests_measures.rs:224-231`).

## What each route answers

| Route | Case | Answer | Ref |
|---|---|---|---|
| test | the chunk is there | 200, no body | `src/handlers.rs:116` |
| test | the chunk is not there | 204 | `:117` |
| upload | chunk saved, file incomplete | 200, `{"complete":false,"finalFilename":null}` | `:181-187`, `:214-222` |
| upload | last chunk | 200, `{"complete":true,"finalFilename":"<clean name>"}` | `:183-185`, `:214-222` |
| upload | a chunk already there | not written again; the answer of the two cases above | `:173-179` |
| upload | a multipart body that cannot be read to its end | the status of its `MultipartError`: 413 over the body limit of axum | `:129`, `:160` |
| preview | an SVG | 200, the file, `Content-Type: image/svg+xml`, `Content-Disposition: inline; filename="<name>"` | `:227-230`, `:246-255` |
| preview | an image | 200, the thumbnail — the file with `original=1` —, the type of the stored file, the same disposition | `:231-234`, `:246-255` |
| preview | any other file that exists | 200, the icon, `image/png`, `inline; filename="icon.png"`, `Content-Length` | `:235-238`, `:281-291` |
| preview | no file | 404 | `:96`, `:239-240` |
| preview | a stored file whose name a header cannot carry (a control character) | 500, logged as an error | `:256-260` |
| delete | a file of the temporary storage, a sub-folder included, there or not | 204 | `:63` |
| delete | a refusal, as `is_refusal` tells it (`:317-322`): `ResumableError::InvalidArgument`, a name that does not start with `@bltmp/` (another alias, no alias, `@bltmp` alone); `FileProviderError::PathTraversalDetected`, a path that climbs out of the storage (`@bltmp/../outside.txt`) | 403, logged as a warning | `:64-68` |
| any | another error of the service or of the `FileProvider` | 500, logged as an error by `failure` (`:325-329`) | `:69`, `:97`, `:118`, `:155` |

The JSON of the upload is written by `chunk_response` (`:214-222`) with `serde_json`, under
`application/json; charset=UTF-8`; `complete` is `true` when the assembly gave a name that is not empty (`:215`). The
headers of a preview are written by `stream_response` (`:246-262`), its content a stream (`Body::from_stream`,
`:253`); the disposition is built from the bytes of the name (`:248`), so that they travel as they are. An answer
without a content is a status alone (`.into_response()` of a `StatusCode`); the `Router` of axum tells its length,
`Content-Length: 0` (`tests/preview_measures.rs:129-131`).

The icon is read by the handler (`filetype_icon`, `src/handlers.rs:266-278`): `<extension>.png` of the folder
`filetype_icon_alias` of the configuration, its `file.png` otherwise, and `CacheFile::filetype_icon(extension)` of
`blackcube-fileprovider` when the configuration tells no folder or when the folder has neither. The extension is what
follows the last `.` of the name, in lower case (`extension`, `:295-302`); the folder is read as it is written
(`format!("{folder}{extension}.png")`, `:270`).

Three logs, by `tracing`: the warning `Temporary file deletion refused` with `name` and `exception` (`:65`); the error
`Resumable upload failed` with `name`, the name of the error in the PHP, and `exception` (`:326`); the error
`Resumable preview failed: its name is no header value` with `filename` (`:257`).

Which files are images or an SVG (`is_image`, `is_svg`), the thumbnail and its size are decided by `get_preview` of
`blackcube-resumablejs`; what a deletion refuses, by its `delete_tmp_file`. The branch between an SVG, an image and
an icon (`preview`, `:226-242`) and the status of a refusal are the handlers'.

## Measured

`tests/`, on a real axum `Router` asked with `tower::ServiceExt::oneshot` (`tests/support/mod.rs:489-503`):

| Matter | Ref |
|---|---|
| the three handlers routed, the upload handler under `GET`, `POST`, `PUT` and `DELETE` | `tests/support/mod.rs:411-421` |
| the disposition of `été.jpg` in UTF-8 bytes | `tests/support/mod.rs:370-375`, a request of the preview measurement |
| the Cests of `blackcube/resumable`: upload 8, delete 8, preview 10, flow 5 | `tests/resumable_upload.rs:13-202`, `tests/resumable_delete.rs:32-142`, `tests/resumable_preview.rs:33-163`, `tests/resumable_flow.rs:16-244` |
| `tests/support/php-resumable.json`: the 24 chunk numbers cast | `tests/requests_measures.rs:72-84` |
| `tests/support/php-resumable.json`: the upload, the answers and the chunks left behind | `tests/requests_measures.rs:86-305` |
| `tests/support/php-resumable.json`: the deletion | `tests/requests_measures.rs:307-375` |
| `tests/support/php-resumable-preview.json`: 97 answers of the preview | `tests/preview_measures.rs:242-291` |
