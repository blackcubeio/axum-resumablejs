//! The routes of the resumable upload, for an axum application — the `Handlers` of `blackcube/resumable`. The
//! application mounts them itself, where it wants and behind the layers it wants; nothing here is mounted for it:
//!
//! ```text
//! Router::new()
//!     .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
//!     .route("/upload/preview", get(resumable_preview_handler))
//!     .route("/upload/delete", delete(resumable_delete_handler))
//!     .with_state(Arc::new(service))
//! ```
//!
//! The state is an `Arc<ResumableService>`, or the state of the application when it gives one (`FromRef`). A chunk is
//! read in memory before it is saved: the body limit of axum (`DefaultBodyLimit`, 2 MiB) is to be raised above the
//! size of a chunk when the application sets a larger one.

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::multipart::MultipartError;
use axum::extract::{FromRequest, Multipart, Query, Request, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::{HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use blackcube_fileprovider::{CacheFile, FileProviderError};
use blackcube_php_compat::php_integer;
use blackcube_resumablejs::{ResumableConfig, ResumableError, ResumablePreview, ResumableService};
use tokio_util::io::ReaderStream;

/// The name of the part that carries the chunk.
const FILE_PARAMETER: &str = "file";

/// The content type an SVG is answered under, whatever its stored file is told to be.
const SVG_MIME_TYPE: &str = "image/svg+xml";

/// The icon of the files whose extension has none, in the folder of the application: `file.png`.
const DEFAULT_ICON: &str = "file";

/// Handler for file upload via Resumable.js — `ResumableUploadHandler`.
///   - `GET`: test if a chunk exists (for resume), from the query: `200` present, `204` absent, `400` without
///     `resumableIdentifier`, `resumableFilename` or `resumableChunkNumber`;
///   - any other method: upload a chunk, from a multipart body — the `resumable*` fields of Resumable.js and the
///     chunk as `file`. The chunk is saved when it is not there yet, the file assembled when its last chunk is in:
///     `200` and `{"complete": bool, "finalFilename": string|null}`; `400` when a field or the chunk is missing, or
///     when the body is not a multipart one.
pub async fn resumable_upload_handler(State(service): State<Arc<ResumableService>>, request: Request) -> Response {
    if request.method() == Method::GET {
        let params = query_params(request.uri());

        test_chunk(&service, &params).await
    } else {
        upload_chunk(&service, request).await
    }
}

/// Handler for temporary file deletion — `ResumableDeleteHandler`. Deletes ONLY a file of the temporary store, named
/// by `name` in the query (`@bltmp/<file>`): `204`, the file being there or not; `403` for anything outside the
/// temporary store and for a path that climbs out of it; `400` without `name`.
pub async fn resumable_delete_handler(State(service): State<Arc<ResumableService>>, uri: Uri) -> Response {
    let params = query_params(&uri);
    let status = match params.get("name").filter(|name| name.is_empty() == false) {
        Some(name) => match service.delete_tmp_file(name).await {
            Ok(()) => StatusCode::NO_CONTENT,
            Err(error) if is_refusal(&error) == true => {
                tracing::warn!(name = %name, exception = %error, "Temporary file deletion refused");

                StatusCode::FORBIDDEN
            }
            Err(error) => failure(&error),
        },
        None => StatusCode::BAD_REQUEST,
    };

    status.into_response()
}

/// Handler for uploaded file previews — `ResumablePreviewHandler`. The file is named by `name` in the query, in the
/// temporary store (`@bltmp/<file>`) or under any other alias of the file provider:
///   - an SVG: the file as it is, under `image/svg+xml`;
///   - an image: a thumbnail of the size of the configuration, the file as it is with `original=1`, under the MIME
///     type of the stored file;
///   - any other file that exists: the icon of its extension, a PNG named `icon.png`.
///
/// `400` without `name`, `404` when the file does not exist. The content comes `inline`, under its name.
///
/// The icon is `<extension>.png` of the folder of the application (`filetype_icon_alias`), its `file.png` otherwise;
/// where the application tells no folder, and where its folder has neither — the PHP answers `404` there —, the icon
/// is the one of the file provider.
pub async fn resumable_preview_handler(State(service): State<Arc<ResumableService>>, uri: Uri) -> Response {
    let params = query_params(&uri);
    let original = params.get("original").is_some_and(|original| original == "1");

    match params.get("name").filter(|name| name.is_empty() == false) {
        Some(name) => match preview(&service, name, original).await {
            Ok(Some(response)) => response,
            Ok(None) => StatusCode::NOT_FOUND.into_response(),
            Err(error) => failure(&error).into_response(),
        },
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn test_chunk(service: &ResumableService, params: &HashMap<String, String>) -> Response {
    let status = match (
        resumable_param(params, "Identifier"),
        resumable_param(params, "Filename"),
        resumable_param(params, "ChunkNumber"),
    ) {
        (Some(identifier), Some(filename), Some(chunk_number)) => {
            let filename = ResumableConfig::clean_filename(filename);

            match service
                .chunk_exists(identifier, &filename, php_integer(chunk_number))
                .await
            {
                Ok(true) => StatusCode::OK,
                Ok(false) => StatusCode::NO_CONTENT,
                Err(error) => failure(&error),
            }
        }
        _ => StatusCode::BAD_REQUEST,
    };

    status.into_response()
}

async fn upload_chunk(service: &ResumableService, request: Request) -> Response {
    let parts = match Multipart::from_request(request, &()).await {
        Ok(multipart) => read_parts(multipart).await.map_err(|error| error.status()),
        Err(_) => Err(StatusCode::BAD_REQUEST),
    };

    match parts {
        Ok((params, file)) => match (
            resumable_param(&params, "Identifier"),
            resumable_param(&params, "Filename"),
            resumable_param(&params, "ChunkNumber"),
            resumable_param(&params, "TotalChunks"),
            file,
        ) {
            (Some(identifier), Some(filename), Some(chunk_number), Some(total_chunks), Some(file)) => {
                let filename = ResumableConfig::clean_filename(filename);
                let saved = save_chunk(
                    service,
                    identifier,
                    &filename,
                    php_integer(chunk_number),
                    php_integer(total_chunks),
                    &file,
                )
                .await;

                match saved {
                    Ok(final_filename) => chunk_response(final_filename),
                    Err(error) => failure(&error).into_response(),
                }
            }
            _ => StatusCode::BAD_REQUEST.into_response(),
        },
        Err(status) => status.into_response(),
    }
}

/// The chunk saved when it is not there yet, and the file assembled when all its chunks are: its final name then.
async fn save_chunk(
    service: &ResumableService,
    identifier: &str,
    filename: &str,
    chunk_number: i64,
    total_chunks: i64,
    file: &Bytes,
) -> Result<Option<String>, ResumableError> {
    if service.chunk_exists(identifier, filename, chunk_number).await? == false {
        let mut stream: &[u8] = file;

        service
            .save_chunk(identifier, filename, chunk_number, &mut stream)
            .await?;
    }

    let mut final_filename = None;

    if service.is_complete(identifier, filename, total_chunks).await? == true {
        final_filename = Some(service.assemble(identifier, filename).await?);
    }

    Ok(final_filename)
}

/// The parts of the body as PHP sorts them: the ones without a filename are the fields (the last of a name wins),
/// the one named `file` that has a filename is the chunk.
async fn read_parts(mut multipart: Multipart) -> Result<(HashMap<String, String>, Option<Bytes>), MultipartError> {
    let mut params = HashMap::new();
    let mut file = None;

    while let Some(field) = multipart.next_field().await? {
        let name = field.name().unwrap_or_default().to_string();

        if field.file_name().is_some() == true {
            let contents = field.bytes().await?;

            if name == FILE_PARAMETER {
                file = Some(contents);
            }
        } else {
            params.insert(name, field.text().await?);
        }
    }

    Ok((params, file))
}

/// The answer to an uploaded chunk — the JSON of the PHP, under its content type.
fn chunk_response(final_filename: Option<String>) -> Response {
    let is_complete = final_filename.as_deref().is_some_and(|name| name.is_empty() == false);
    let body = serde_json::json!({
        "complete": is_complete,
        "finalFilename": final_filename,
    });

    ([(CONTENT_TYPE, "application/json; charset=UTF-8")], body.to_string()).into_response()
}

/// The answer to a preview, none when there is nothing to answer with: the file of an SVG or of an image that does
/// not exist, any other file that does not exist.
async fn preview(service: &ResumableService, name: &str, original: bool) -> Result<Option<Response>, ResumableError> {
    if service.is_svg(name) == true {
        let preview = service.get_preview(name, true).await?;

        Ok(preview.map(|preview| stream_response(preview, Some(SVG_MIME_TYPE))))
    } else if service.is_image(name) == true {
        let preview = service.get_preview(name, original).await?;

        Ok(preview.map(|preview| stream_response(preview, None)))
    } else if service.file_exists(name).await? == true {
        Ok(Some(icon_response(
            filetype_icon(service.get_config(), &extension(name)).await,
        )))
    } else {
        Ok(None)
    }
}

/// Stream a response with the preview, under its MIME type or the one forced. A name a header cannot carry (a
/// control character) is a `500`.
fn stream_response(preview: ResumablePreview, force_mime_type: Option<&str>) -> Response {
    let content_type = HeaderValue::from_str(force_mime_type.unwrap_or(&preview.mime_type));
    let disposition = HeaderValue::from_bytes(format!("inline; filename=\"{}\"", preview.filename).as_bytes());

    match (content_type, disposition) {
        (Ok(content_type), Ok(disposition)) => (
            [(CONTENT_TYPE, content_type), (CONTENT_DISPOSITION, disposition)],
            Body::from_stream(ReaderStream::new(preview.stream)),
        )
            .into_response(),
        _ => {
            tracing::error!(filename = %preview.filename, "Resumable preview failed: its name is no header value");

            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The icon of an extension: `<extension>.png` of the folder of the application, its `file.png` otherwise, and the
/// icon of the file provider when the application tells no folder or when its folder has neither.
async fn filetype_icon(config: &ResumableConfig, extension: &str) -> Vec<u8> {
    let mut icon = None;

    if let Some(folder) = config.get_filetype_icon_alias() {
        icon = tokio::fs::read(format!("{folder}{extension}.png")).await.ok();

        if icon.is_none() == true {
            icon = tokio::fs::read(format!("{folder}{DEFAULT_ICON}.png")).await.ok();
        }
    }

    icon.unwrap_or_else(|| CacheFile::filetype_icon(extension).to_vec())
}

/// The answer to the preview of a file that is neither an image nor an SVG: its icon, a PNG.
fn icon_response(icon: Vec<u8>) -> Response {
    (
        [
            (CONTENT_TYPE, "image/png".to_string()),
            (CONTENT_DISPOSITION, "inline; filename=\"icon.png\"".to_string()),
            (CONTENT_LENGTH, icon.len().to_string()),
        ],
        icon,
    )
        .into_response()
}

/// `strtolower(pathinfo($name, PATHINFO_EXTENSION))` of PHP: what follows the last `.` of the basename, in lower
/// case; empty when it has none.
fn extension(name: &str) -> String {
    let path = name.trim_end_matches('/');
    let basename = path.rfind('/').map_or(path, |position| &path[position + 1..]);

    basename
        .rfind('.')
        .map_or(String::new(), |position| basename[position + 1..].to_ascii_lowercase())
}

/// The parameters of the query; none when the query cannot be read.
fn query_params(uri: &Uri) -> HashMap<String, String> {
    Query::<HashMap<String, String>>::try_from_uri(uri)
        .map(|Query(params)| params)
        .unwrap_or_default()
}

/// A parameter of Resumable.js: `resumable<Name>`.
fn resumable_param<'a>(params: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    params.get(&format!("resumable{name}")).map(String::as_str)
}

/// What the deletion answers with a 403: a file outside the temporary store, a path that climbs out of it.
fn is_refusal(error: &ResumableError) -> bool {
    matches!(
        error,
        ResumableError::InvalidArgument(_) | ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))
    )
}

/// What the PHP lets through to the error handler of the application: a 500 here, the error in the log.
fn failure(error: &ResumableError) -> StatusCode {
    tracing::error!(name = error.name(), exception = %error, "Resumable upload failed");

    StatusCode::INTERNAL_SERVER_ERROR
}
