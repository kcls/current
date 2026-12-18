//! The notification templates Current installs in odo
//! (src/sqitch/odo-registration) render with their sample data.
//!
//! odo-notify's API compiled a template against its sample data on
//! create and refused one that failed. The sqitch project writes odo's
//! table directly, so this test is that check: without it a broken
//! template would only surface as a render error when a notification is
//! sent. It renders through odo-service's renderer, the one odo-notify
//! uses, with the same helpers.
//!
//! Templates are found by convention: every deploy script that writes
//! template text carries it as a JSON array between `$templates$` tags,
//! one object per template, each with its `sample_data`.

use std::fs;
use std::path::PathBuf;

use odo_service::template::{render, render_text};
use serde_json::Value;

const TAG: &str = "$templates$";

fn deploy_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sqitch/odo-registration/deploy")
}

/// Every `$templates$` block in every deploy script, as (file, templates).
fn template_blocks() -> Vec<(String, Vec<Value>)> {
    let mut blocks = Vec::new();
    let mut paths: Vec<_> = fs::read_dir(deploy_dir())
        .expect("read src/sqitch/odo-registration/deploy")
        .map(|e| e.expect("directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "sql"))
        .collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let sql = fs::read_to_string(&path).expect("read deploy script");
        let mut rest = sql.as_str();
        while let Some(start) = rest.find(TAG) {
            let after = &rest[start + TAG.len()..];
            let end = after
                .find(TAG)
                .unwrap_or_else(|| panic!("{name}: unterminated {TAG} block"));
            let templates: Vec<Value> = serde_json::from_str(&after[..end])
                .unwrap_or_else(|e| panic!("{name}: {TAG} block is not a JSON array: {e}"));
            blocks.push((name.clone(), templates));
            rest = &after[end + TAG.len()..];
        }
    }
    blocks
}

#[test]
fn every_registered_template_renders_with_its_sample_data() {
    let blocks = template_blocks();
    let count: usize = blocks.iter().map(|(_, t)| t.len()).sum();
    // The baseline alone installs eight; finding none means the
    // convention above was broken, not that there is nothing to check.
    assert!(count >= 8, "found only {count} templates in {TAG} blocks");

    let mut failures = Vec::new();
    for (file, templates) in &blocks {
        for t in templates {
            let code = t["code"].as_str().unwrap_or("<no code>");
            let sample = t.get("sample_data").cloned().unwrap_or(Value::Null);
            if !sample.is_object() {
                failures.push(format!("{file} {code}: no sample_data object"));
                continue;
            }
            // As odo-notify sends them: subject and text body as text,
            // the HTML body with its variables escaped.
            for (field, html) in [
                ("subject_template", false),
                ("body_template", false),
                ("body_template_html", true),
            ] {
                let Some(text) = t[field].as_str() else {
                    continue;
                };
                let rendered = if html {
                    render(text, &sample)
                } else {
                    render_text(text, &sample)
                };
                if let Err(e) = rendered {
                    failures.push(format!("{file} {code} {field}: {e}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "templates that fail to render:\n{}",
        failures.join("\n")
    );
}

#[test]
fn a_broken_template_is_caught() {
    // The check itself: an unclosed block fails to render.
    assert!(render_text("{{#if x}}unclosed", &serde_json::json!({"x": true})).is_err());
}
