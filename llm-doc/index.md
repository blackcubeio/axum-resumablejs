# axum-resumablejs — LLM index

**Role:** the routes of `blackcube/resumable` (PHP) for an axum application. Three public handlers —
`resumable_upload_handler` (test a chunk, upload a chunk), `resumable_preview_handler` (preview a file),
`resumable_delete_handler` (delete a temporary file) — on the `ResumableService` of `blackcube-resumablejs`, which the
application builds on its `FileProvider` and gives to its router in an `Arc`; the application routes the handlers
under its paths and behind its layers. No route mounted by the crate. The client is
`@blackcube/aurelia-bridge-resumablejs`; the same routes for NestJS are `@blackcube/nestjs-resumablejs`.

## Crate card

| | |
|---|---|
| Crate | `axum-resumablejs` 1.0.0, edition 2024 (`Cargo.toml:2-4`) |
| Entry point | the root of the crate only (`src/lib.rs:13`): `resumable_delete_handler`, `resumable_preview_handler`, `resumable_upload_handler` |
| Handlers | `resumable_upload_handler` (`src/handlers.rs:46-54`), `resumable_delete_handler` (`:59-75`), `resumable_preview_handler` (`:89-101`); their state is `Arc<ResumableService>` |
| Routes | none mounted; as the application routes them: `GET <path>` and `POST <path>` to the upload handler, `GET <path>/preview` to the preview handler, `DELETE <path>/delete` to the delete handler (`src/handlers.rs:5-9`) |
| Packaged | `src/**`, `tests/*.rs`, `tests/support/**`, `docs/**`, `llm-doc/**`, `README.md`, `CHANGELOG.md`, `LICENSE.md` (`Cargo.toml:14`) |
| Requires | `axum` 0.8 without its default features, with `multipart` and `query`; `blackcube-fileprovider` 1.2, `blackcube-php-compat` 1.1, `blackcube-resumablejs` 2.0, `serde_json` 1, `tokio` 1 (`fs`), `tokio-util` 0.7 (`io`), `tracing` 0.1 (`Cargo.toml:16-30`); the feature `image` of `blackcube-fileprovider`, a default one, for the thumbnails |
| Service | `ResumableService` of `blackcube-resumablejs` — not re-exported: imported from that crate |
| PHP counterpart | `blackcube/resumable` (`ResumableUploadHandler`, `ResumablePreviewHandler`, `ResumableDeleteHandler`) |
| Client | `@blackcube/aurelia-bridge-resumablejs` (`blak-upload`) |
| License | BSD-3-Clause |

## Rules

- The crate mounts no route by itself: the three handlers are public `async fn` (`src/handlers.rs:46`, `:59`, `:89`).
  The routes exist where the application routes them (`Router::route`), behind its layers (`:1-10`).
- Each handler takes `State<Arc<ResumableService>>` (`:46`, `:59`, `:89`): the state of the router is that `Arc`, or
  a state of the application that gives it (`FromRef`, `:12`).
- The crate builds no service and re-exports none (`src/lib.rs:13`): the application builds one `ResumableService`
  (`ResumableService::new(file_provider, config)` of `blackcube-resumablejs`) and gives it to `with_state` in an
  `Arc`.
- `resumable_upload_handler`, `GET` (`src/handlers.rs:47-50`): 400 unless `resumableIdentifier`, `resumableFilename`
  and `resumableChunkNumber` are parameters of the query (`:104-109`, `:121`) — a field sent as a list
  (`resumableIdentifier[]`) is another name, so none; an empty string is one. The filename is cleaned
  (`ResumableConfig::clean_filename`, `:110`) and the chunk number cast as the `(int)` of the PHP casts it
  (`php_integer`, `:113`: `1abc` is 1, `abc` is 0). Then `chunk_exists`: `true` → 200, `false` → 204 (`:116-117`).
- `resumable_upload_handler`, any other method (`:51-53`): the body is read as a multipart one (`:128`) — a JSON body
  is none: 400 (`:130`); a multipart body that cannot be read to its end answers the status of its `MultipartError`
  (`:129`), 413 over the body limit of axum. 400 unless the four fields are there and the part `file` has a filename
  (`:134-141`, `:158`, `:199-204`). Then `save_chunk` (`:165-188`): the chunk saved unless it is already there, the
  file assembled when `is_complete`; the answer is the JSON `{"complete": …, "finalFilename": …}` under
  `application/json; charset=UTF-8` (`:214-222`).
- `resumable_preview_handler`: 400 unless `name` is a non-empty parameter of the query (`:93`, `:99`); `original` is
  `true` for `1` and for nothing else (`:91`); `preview(&service, name, original)` (`:94`, `:226-242`); `None` → 404
  (`:96`); else the content under `Content-Type` and `Content-Disposition: inline; filename="<filename>"`
  (`:246-262`), with `Content-Length` for an icon (`:281-291`).
- The disposition is written from the bytes of the name (`HeaderValue::from_bytes`, `:248`): `filename="été.jpg"`
  travels as the PHP sends it. A name a header cannot carry (a control character) is a 500 (`:256-260`).
- `resumable_delete_handler`: 400 unless `name` is a non-empty parameter of the query (`:61`, `:71`);
  `delete_tmp_file(name)` → 204 (`:62-63`); a refusal — `is_refusal(&error)` (`:317-322`): a name outside `@bltmp/`,
  a path that climbs out of it — is a 403 logged as a warning (`:64-68`), as the PHP was measured to answer both; any
  other error is a 500 (`:69`).
- A refusal is a status without a body (`StatusCode::BAD_REQUEST`, `NOT_FOUND`, `FORBIDDEN`, `.into_response()`).
- An error of the service or of the `FileProvider` (the thumbnail of a text named as an image, a name cleaned to
  nothing) is a 500 without a body, logged as an error (`failure`, `:325-329`).
- A handler is a plain function: a handler of the application calls it (`resumable_preview_handler(state, uri).await`)
  and works on the `Response` it answers.

## Parts

| File | Content | Read when |
|---|---|---|
| `state.md` | The state of the routes: `Arc<ResumableService>`, how the application builds it and gives it, the options, what the handlers call on it. | before building the router |
| `handlers.md` | The three handlers: each route, what it reads, what it answers, the logs. | before routing a handler or wiring a client |
| `integration.md` | Installation, state, routes, client, differences with the PHP, tests and their references. | before plugging the crate in or running its tests |
| `extension.md` | What extends (the paths, the layers, a handler wrapped, the service), what does not. | before changing or extending the crate |

A bare reference (`:n`) points into the file named last before it.
