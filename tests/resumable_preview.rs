//! THE PREVIEW ROUTE of blackcube/resumable — the tests of its `ResumablePreviewCest`, on the application of the
//! functional tests: `resumable_preview_handler` on a real axum `Router`, the temporary store on the filesystem
//! `FILESYSTEM_TYPE` tells. No mock.
//!
//! Where the Cest draws an image with GD, the image is one the PHP drew for the measurement of the preview: its size
//! is not the one of the Cest, which looks at the status and at the content type of the answer.

mod support;

use axum::http::StatusCode;
use support::TestApp;

const UPLOAD_ENDPOINT: &str = "/upload";
const PREVIEW_ENDPOINT: &str = "/upload/preview";

/// Helper to upload a file and get its final filename.
async fn upload_file(app: &TestApp, test_file: &[u8], filename: &str) -> String {
    let identifier = support::uniqid("preview-");
    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &support::fields(&identifier, filename, "1", "524288", &test_file.len().to_string(), "1"),
            Some(test_file),
        )
        .await;

    answer.json()["finalFilename"]
        .as_str()
        .expect("the final filename")
        .to_string()
}

/// Preview PNG image from @bltmp.
#[tokio::test]
async fn preview_tmp_png_image() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let final_filename = upload_file(&app, &support::test_content("png"), "test.png").await;

    let answer = app.preview(&format!("@bltmp/{final_filename}")).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("content-type"), "image/png");
}

/// Preview JPEG image from @bltmp.
#[tokio::test]
async fn preview_tmp_jpeg_image() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let final_filename = upload_file(&app, &support::test_content("jpg"), "photo.jpg").await;

    let answer = app.preview(&format!("@bltmp/{final_filename}")).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("content-type"), "image/jpeg");
}

/// Preview with original=1 parameter.
#[tokio::test]
async fn preview_original() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let image = support::test_content("png");
    let final_filename = upload_file(&app, &image, "big.png").await;

    let answer = app
        .get(
            PREVIEW_ENDPOINT,
            &[("name", &format!("@bltmp/{final_filename}")), ("original", "1")],
        )
        .await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("content-type"), "image/png");
    assert_eq!(answer.contents, image);
}

/// Preview SVG file (should stream directly).
#[tokio::test]
async fn preview_svg() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let svg = support::test_content("svg");
    let final_filename = upload_file(&app, &svg, "icon.svg").await;

    let answer = app.preview(&format!("@bltmp/{final_filename}")).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("content-type"), "image/svg+xml");
    assert_eq!(answer.contents, svg);
}

/// Preview non-image file returns icon.
#[tokio::test]
async fn preview_non_image() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let final_filename = upload_file(&app, b"%PDF-1.4 fake pdf content", "doc.pdf").await;

    let answer = app.preview(&format!("@bltmp/{final_filename}")).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("content-type"), "image/png");
}

/// Preview text file returns icon.
#[tokio::test]
async fn preview_text_file() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let final_filename = upload_file(&app, b"Some text content", "readme.txt").await;

    let answer = app.preview(&format!("@bltmp/{final_filename}")).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("content-type"), "image/png");
}

/// Preview non-existent file returns 404.
#[tokio::test]
async fn preview_not_found() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.preview("@bltmp/notfound.jpg").await;

    assert_eq!(answer.status, StatusCode::NOT_FOUND);
}

/// Preview without name parameter returns 400.
#[tokio::test]
async fn preview_missing_param() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.get(PREVIEW_ENDPOINT, &[]).await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}

/// Preview with empty name returns 400.
#[tokio::test]
async fn preview_empty_name() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.preview("").await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}

/// Preview GIF image.
#[tokio::test]
async fn preview_gif_image() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let final_filename = upload_file(&app, &support::test_content("gif"), "animation.gif").await;

    let answer = app.preview(&format!("@bltmp/{final_filename}")).await;

    assert_eq!(answer.status, StatusCode::OK);
}
