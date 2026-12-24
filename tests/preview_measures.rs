//! THE PREVIEW ROUTE AGAINST THE PHP — `requests` of `tests/support/php-resumable-preview.json` holds what
//! `ResumablePreviewHandler` of blackcube/resumable answered, PHP 8.5 and GD 2.3.3, to 97 requests over 22 stored
//! files (images under several extensions, an SVG, a PDF, texts, a text named as an image), over names nothing
//! answers to and over six configurations (the size of a thumbnail, the folder of the file type icons): the status,
//! the headers and the content of each answer — its length, its SHA-1, its size when it is an image —, or the error
//! raised. Each request is asked again here to `resumable_preview_handler` on a real axum `Router`, the stored files
//! on local filesystems as the measurement was taken.
//!
//! What is compared: the status and every header as they are; a content that comes as it is stored and an icon byte
//! for byte, by their length and their SHA-1; a thumbnail by its format and its size, its pixels being the matter of
//! `blackcube-fileprovider`.
//!
//! Two answers are not the ones of the PHP, and the measurement is left as it was taken:
//!   - where the PHP raises (`DecoderException`, the thumbnail of a text named as an image) the error goes to the
//!     error handler of its application: the answer is a `500` here;
//!   - where the folder of the icons of the application has neither the icon of the extension nor `file.png`, the
//!     PHP answers `404`: the answer is the icon of the file provider here, the one the PHP was measured to answer to
//!     the same request without a folder of icons.

mod support;

use std::collections::{BTreeMap, BTreeSet};

use axum::http::StatusCode;
use axum::http::header::CONTENT_LENGTH;
use blackcube_fileprovider::{FileConfig, FileProvider, Filesystem};
use blackcube_resumablejs::ResumableConfig;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use support::{Answer, TestApp, TestFiles};

const PREVIEW_ENDPOINT: &str = "/upload/preview";

/// The group of the test, the folder its filesystems and its icons are under.
const GROUP: &str = "preview";

/// `sha1()` of the PHP.
fn sha1(contents: &[u8]) -> String {
    support::bin2hex(Sha1::digest(contents).as_slice())
}

/// The provider of the measurement: `@bltmp` and `@blfs` on local folders of the test, its files written.
async fn measured_provider(files: &TestFiles, measurement: &Value) -> FileProvider {
    let provider = files.create_local_provider(GROUP);

    for (path, kind) in measurement["files"].as_object().expect("the measurement has files") {
        let kind = kind.as_str().expect("a kind of content");
        let content = support::hex(
            measurement["contents"][kind]
                .as_str()
                .expect("a content of the measurement"),
        );

        provider
            .write(path, &content, FileConfig::default())
            .await
            .expect("a file of the measurement is written");
    }

    provider
}

/// The icons of the application of the measurement, written under the folder of the test as it names them:
/// `icons/pdf.png`, `icons/file.png`, `icons-without-default/pdf.png`.
fn write_icons(files: &TestFiles, measurement: &Value) {
    for (path, written) in measurement["icons"].as_object().expect("the measurement has icons") {
        let path = std::path::PathBuf::from(format!("{}/{path}", files.path(Some(GROUP))));

        std::fs::create_dir_all(path.parent().expect("an icon is in a folder")).expect("the folder of the icons");
        std::fs::write(path, support::hex(written.as_str().expect("an icon"))).expect("an icon is written");
    }
}

/// The folder of the disk an alias of the measurement stands for: the folders it names its icons under, and for
/// `@missingIcons/` a folder that does not exist.
fn icons_folder(files: &TestFiles, alias: &str) -> String {
    let folder = match alias {
        "@icons/" => "icons/",
        "@iconsWithoutDefault/" => "icons-without-default/",
        "@missingIcons/" => "missing-icons/",
        other => panic!("an alias the measurement does not have: {other}"),
    };

    format!("{}/{folder}", files.path(Some(GROUP)))
}

/// A configuration of the measurement, by its name: the size of its thumbnails, the folder of its icons.
fn config(files: &TestFiles, measurement: &Value, name: &Value) -> ResumableConfig {
    let config = &measurement["configs"][name.as_str().expect("a configuration has a name")];
    let size = |name: &str| u32::try_from(config[name].as_u64().expect("a size")).expect("a size in pixels");

    ResumableConfig {
        thumbnail_width: size("thumbnailWidth"),
        thumbnail_height: size("thumbnailHeight"),
        filetype_icon_alias: config["filetypeIconAlias"]
            .as_str()
            .map(|alias| icons_folder(files, alias)),
        ..ResumableConfig::default()
    }
}

/// The parameters of the query of a case; none when the measurement writes an empty list.
fn query(case: &Value) -> Vec<(String, String)> {
    case["query"]
        .as_object()
        .map(|query| {
            query
                .iter()
                .map(|(name, value)| (name.clone(), value.as_str().expect("a parameter").to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// The SHA-1 of what is answered as it is stored: the contents of the files, the icons of the application.
fn untouched(measurement: &Value) -> BTreeSet<String> {
    ["contents", "icons"]
        .iter()
        .flat_map(|key| {
            measurement[*key]
                .as_object()
                .expect("contents of the measurement")
                .values()
        })
        .map(|written| sha1(&support::hex(written.as_str().expect("a content"))))
        .collect()
}

/// The headers of an answer as the measurement writes them: by their names, sorted; an empty list without any. The
/// length the axum `Router` tells of an answer without a content (`content-length: 0`) is the server's, not the
/// handler's: it is left out, as the measurement was taken before the server of the PHP.
fn headers(answer: &Answer) -> Value {
    let headers = answer
        .headers
        .keys()
        .filter(|name| *name != CONTENT_LENGTH || answer.contents.is_empty() == false)
        .map(|name| (name.as_str().to_string(), answer.header(name.as_str())))
        .collect::<BTreeMap<String, String>>();

    if headers.is_empty() == true {
        json!([])
    } else {
        json!(headers)
    }
}

/// Whether the PHP answers `404` for want of an icon in the folder of the application: a stored file, a
/// configuration that tells a folder.
fn is_without_icon(measurement: &Value, case: &Value) -> bool {
    let config = &measurement["configs"][case["config"].as_str().expect("a configuration has a name")];
    let is_stored = case["query"]["name"]
        .as_str()
        .is_some_and(|name| measurement["files"].get(name).is_some());

    config["filetypeIconAlias"].is_null() == false && case["answer"]["status"] == 404 && is_stored == true
}

/// The answer of the PHP to the same query without a folder of icons.
fn default_answer<'a>(cases: &'a [Value], case: &Value) -> &'a Value {
    cases
        .iter()
        .find(|other| other["config"] == "default" && other["query"] == case["query"])
        .map(|other| &other["answer"])
        .expect("the query is measured without a folder of icons")
}

/// What differs between the content of an answer and what the PHP measured of its own.
fn compare_content(measured: &Value, untouched: &BTreeSet<String>, contents: &[u8]) -> Vec<String> {
    let mut differences = Vec::new();
    let measured_sha1 = measured["sha1"].as_str().expect("a content has a SHA-1");
    let is_icon = measured["headers"].get("content-length").is_some();

    if untouched.contains(measured_sha1) == true || is_icon == true || measured["length"] == 0 {
        if sha1(contents) != measured_sha1 || Some(contents.len() as u64) != measured["length"].as_u64() {
            differences.push(format!(
                "{} bytes {}, the PHP {} bytes {measured_sha1}",
                contents.len(),
                sha1(contents),
                measured["length"]
            ));
        }
    } else {
        let head = support::hex(measured["head"].as_str().expect("a content has a head"));
        let format = image::guess_format(contents).ok();

        if format.is_none() == true || format != image::guess_format(&head).ok() {
            differences.push(format!("format {format:?}, head of the PHP {}", measured["head"]));
        } else {
            let size = image::load_from_memory(contents)
                .map(|image| [u64::from(image.width()), u64::from(image.height())])
                .ok();

            if size
                != Some([
                    measured["width"].as_u64().unwrap_or(0),
                    measured["height"].as_u64().unwrap_or(0),
                ])
            {
                differences.push(format!(
                    "size {size:?}, the PHP {}x{}",
                    measured["width"], measured["height"]
                ));
            }
        }
    }

    differences
}

/// What differs between an answer and the one the PHP measured.
fn compare(measured: &Value, untouched: &BTreeSet<String>, answer: &Answer) -> Vec<String> {
    let mut differences = compare_content(measured, untouched, &answer.contents);

    if measured["status"] != answer.status.as_u16() {
        differences.push(format!("status {}, the PHP {}", answer.status, measured["status"]));
    }
    if measured["headers"] != headers(answer) {
        differences.push(format!("headers {}, the PHP {}", headers(answer), measured["headers"]));
    }

    differences
}

/// What differs between an answer and a `500` without a header nor a content.
fn compare_failure(answer: &Answer) -> Vec<String> {
    let mut differences = Vec::new();

    if answer.status != StatusCode::INTERNAL_SERVER_ERROR {
        differences.push(format!("status {}, a 500 where the PHP raises", answer.status));
    }
    if headers(answer) != json!([]) || answer.contents.is_empty() == false {
        differences.push(format!(
            "headers {} and {} bytes, nothing where the PHP raises",
            headers(answer),
            answer.contents.len()
        ));
    }

    differences
}

#[tokio::test(flavor = "multi_thread")]
async fn every_request_of_the_measurement_is_answered_as_the_php_answers_it() {
    let files = support::test_files();
    let measurement = support::preview_measurement();
    let provider = measured_provider(&files, &measurement).await;
    let untouched = untouched(&measurement);
    let cases = measurement["requests"]
        .as_array()
        .expect("the measurement has requests");
    let mut differences = Vec::new();
    let mut raised = 0;
    let mut without_icon = 0;

    write_icons(&files, &measurement);

    for (index, case) in cases.iter().enumerate() {
        let app = TestApp::with_config(&provider, config(&files, &measurement, &case["config"]));
        let query = query(case);
        let params = query
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect::<Vec<(&str, &str)>>();
        let answer = app.get(PREVIEW_ENDPOINT, &params).await;
        let found = if case.get("error").is_some() == true {
            raised += 1;

            compare_failure(&answer)
        } else if is_without_icon(&measurement, case) == true {
            without_icon += 1;

            compare(default_answer(cases, case), &untouched, &answer)
        } else {
            compare(&case["answer"], &untouched, &answer)
        };

        for difference in found {
            differences.push(format!("#{index} {} {}: {difference}", case["config"], case["query"]));
        }
    }

    assert_eq!(cases.len(), 97);
    assert_eq!(raised, 1);
    assert_eq!(without_icon, 6);
    assert!(
        differences.is_empty(),
        "{} differences with the PHP:\n{}",
        differences.len(),
        differences.join("\n")
    );
}
