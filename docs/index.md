# Documentation — axum-resumablejs

The server side of Resumable.js for an axum application — the routes of `blackcube/resumable` (PHP): the chunks
tested, received and assembled in the temporary storage of `blackcube-fileprovider`, a stored file previewed, the
temporary file deleted on demand. The work is the `ResumableService` of `blackcube-resumablejs`; this crate answers
the requests with it, and the application routes them.

## What this crate gives you

```
  Resumable.js (@blackcube/aurelia-bridge-resumablejs)
     GET  /upload?resumableChunkNumber=3&…          is chunk 3 there?
     POST /upload  multipart: resumable* + file     chunk 3
     GET  /upload/preview?name=%40bltmp%2Fcv.pdf    the preview of the file
     DELETE /upload/delete?name=%40bltmp%2Fcv.pdf   the temporary file
            │
            ▼  the Router of the application: resumable_upload_handler,
               resumable_preview_handler, resumable_delete_handler, behind its layers
            │
            ▼  ResumableService (blackcube-resumablejs), the state of the routes, in an Arc
            │
            ▼  FileProvider (blackcube-fileprovider), the system of @bltmp: local or S3
```

Two parts:

- **The state** — `Arc<ResumableService>`: one `ResumableService` for the application, which builds it on its
  `FileProvider`.
- **The handlers** — `resumable_upload_handler`, `resumable_preview_handler`, `resumable_delete_handler`: the four
  routes, under the paths and behind the layers the application gives them.

## Contents

| File | Topic |
|---|---|
| [installation.md](installation.md) | Install, build the state, mount the handlers, wire the client, the tests |
| [routes.md](routes.md) | Each route: what it receives, what it answers; mounting one another way; the differences with the PHP |

The service itself — its steps, its configuration, what a preview is — is the crate `blackcube-resumablejs`.

## When to use what

| You want to… | Use |
|---|---|
| Receive files from Resumable.js in an axum application | `ResumableService::new(provider, ResumableConfig::default())` in an `Arc`, the state of a `Router` that routes the three handlers |
| Take the service from the state of the application | `impl FromRef<AppState> for Arc<ResumableService>` |
| Change the size of the thumbnails, give your own file type icons | the fields of `ResumableConfig`: `thumbnail_width`, `thumbnail_height`, `filetype_icon_alias` |
| Protect the routes | a layer of the application on the router that mounts them (`route_layer`) |
| Route one of the routes another way | route its handler under another path, or call it from a handler of the application |
| Receive chunks larger than 2 MiB | `DefaultBodyLimit::max(…)` on the upload route |
| Keep the file once the form is posted | `move_file("@bltmp/<name>", "@blfs/…", FileConfig::default())` of the `FileProvider`, in the application |
| Write the routes yourself, or use another framework than axum | `blackcube-resumablejs` alone: its `ResumableService` has no framework |

## Conventions

- **The paths and the layers are the application's.** The crate mounts no route: the routes exist where the
  application routes the handlers.
- **A refusal is a status without a body.** `400`, `403`, `404`: the handlers answer them themselves; a `500` is
  written in the log (`tracing`).
- **The temporary storage only, to write.** The chunks, the assembled file and the deletions stay in `@bltmp`; the
  application moves what it keeps. A preview reads a file under any alias of the `FileProvider`.
- **The PHP is the reference.** The statuses, the JSON of an upload, the headers of a preview: as the handlers of
  `blackcube/resumable` were measured to answer; what differs is listed in [routes.md](routes.md).
