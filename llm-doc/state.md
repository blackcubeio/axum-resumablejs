# axum-resumablejs — State

The crate has no module: the state of the three handlers is an `Arc<ResumableService>` (`src/lib.rs:9`,
`src/handlers.rs:12`), the `ResumableService` of `blackcube-resumablejs`, built by the application. Two ways to give
it to the router.

| State of the router | Lines | Answers |
|---|---|---|
| `Arc<ResumableService>`: `.with_state(Arc::new(service))` | `src/handlers.rs:5-9` | the three handlers take it as it is |
| a state of the application, with `impl FromRef<AppState> for Arc<ResumableService>` | `src/handlers.rs:12` | `State` takes the `Arc` out of the state of the application |

The state (`src/handlers.rs:46`, `:59`, `:89`):

- `State(service): State<Arc<ResumableService>>`, the first argument of each handler; the handlers are not generic,
  the type is `ResumableService` itself.
- one `ResumableService` for the whole application: the `Arc` is what each request clones.
- built by the application: `ResumableService::new(file_provider, config)`; the crate re-exports neither the service
  nor its configuration (`src/lib.rs:13`).
- read by the handlers through `chunk_exists` (`src/handlers.rs:113`, `:173`), `save_chunk` (`:177`), `is_complete`
  (`:183`), `assemble` (`:184`), `delete_tmp_file` (`:62`), `is_svg` (`:227`), `is_image` (`:231`), `get_preview`
  (`:228`, `:232`), `file_exists` (`:235`) and `get_config` (`:237`).

## Options

The two arguments of `ResumableService::new`: the `FileProvider`, then a `ResumableConfig` of `blackcube-resumablejs`.

| Option | Default | Role |
|---|---|---|
| `file_provider` | required | the `FileProvider` of `blackcube-fileprovider` the service works on; its temporary alias (`@bltmp`) is where the chunks and the assembled files go |
| `thumbnail_width` | 200 | the width of a thumbnail |
| `thumbnail_height` | 200 | its height |
| `filetype_icon_alias` | `None`: the icons of `blackcube-fileprovider` | a folder of the disk with its last `/`: `<extension>.png`, `file.png` |

`ResumableConfig` has four other fields — `chunk_size`, `upload_endpoint`, `preview_endpoint`, `delete_endpoint`: no
handler reads them. `filetype_icon_alias` is read by the preview handler itself (`get_filetype_icon_alias`,
`src/handlers.rs:269`); the size of a thumbnail is read by `get_preview` of the service.

```rust
let service = Arc::new(ResumableService::new(provider, ResumableConfig::default()));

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

The handlers take the struct `ResumableService`, not a trait: another service cannot be given to them, see
`extension.md`.

## Tests

`ResumableConfig::default()`: every test application of `tests/support/mod.rs` built by `TestApp::new` (`:398-400`),
its three endpoints set (`:404-409`), the state given as an `Arc<ResumableService>` (`:410-421`). A configuration of
the test: `TestApp::with_config` (`:403-424`), with the thumbnails and the folders of icons of the six configurations
of the measurement (`tests/preview_measures.rs:88-100`, `:258`) — thumbnails of 320 × 240 as the PHP was measured to
make them. No test of the crate gives the service through a state of the application (`FromRef`).
