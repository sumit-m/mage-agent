//! Publishes the message-box panel to the relay, so clients that can't read
//! Buzz Desktop's `custom_harnesses` folder (the web client) can show it.
//!
//! The panel is a NIP-78 application-data event: kind 30078, `d` tag
//! `buzz-composer`, signed with the agent's own key through `buzz raw
//! publish`, so each agent identity has one current panel. Its content is
//! `{"v":1,"harness":"mage","label":"Mage","composer":{…}}`, where `composer`
//! is the same block `install.ps1` writes into `mage.json`, minus the
//! `refresh` commands only Desktop can run. It is rebuilt from `models.ini`,
//! `presets.ini` and `mage assets --json`, and published again whenever the
//! result changes.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{assets, job, models, presets, proc};

pub const KIND: u32 = 30078;
pub const D_TAG: &str = "buzz-composer";
const VERSION: u32 = 1;
/// How often the ini files are read again; an edit shows up within this.
const POLL: Duration = Duration::from_secs(30);
/// Assets change on mage's side, so they are fetched less often.
const ASSETS_EVERY: Duration = Duration::from_secs(15 * 60);
const ASSETS_RETRY: Duration = Duration::from_secs(2 * 60);
/// Nobody waits on this read, unlike Desktop's menu refresh, so a slow link
/// gets longer.
const ASSETS_TIMEOUT: Duration = Duration::from_secs(120);
const PUBLISH_TIMEOUT: Duration = Duration::from_secs(30);

/// Starts publishing when running as an agent (buzz-acp gives the key), unless
/// `MAGE_AGENT_PUBLISH_MENU=0`.
pub fn spawn(config: Arc<job::Config>) {
    if std::env::var_os("BUZZ_PRIVATE_KEY").is_none()
        || std::env::var("MAGE_AGENT_PUBLISH_MENU").as_deref() == Ok("0")
    {
        return;
    }
    std::thread::spawn(move || {
        let mut published: Option<String> = None;
        let mut assets: Option<Vec<Value>> = None;
        let mut next_assets = Instant::now();
        loop {
            if Instant::now() >= next_assets {
                next_assets = match fetch_assets(&config) {
                    Ok(list) => {
                        assets = Some(list);
                        Instant::now() + ASSETS_EVERY
                    }
                    Err(e) => {
                        eprintln!("mage-agent: panel assets not read: {e}");
                        Instant::now() + ASSETS_RETRY
                    }
                };
            }
            let content = content(&composer(config.ini_dir(), assets.as_deref()));
            if published.as_ref() != Some(&content) {
                match publish(&config, &content) {
                    Ok(()) => {
                        eprintln!("mage-agent: panel published to the relay");
                        published = Some(content);
                    }
                    Err(e) => eprintln!("mage-agent: panel not published: {e}"),
                }
            }
            std::thread::sleep(POLL);
        }
    });
}

/// The panel `install.ps1` writes, filled from the ini files and assets.
pub fn composer(ini_dir: Option<&Path>, assets: Option<&[Value]>) -> Value {
    let mut composer = base();
    if let Some(dir) = ini_dir {
        if let Err(e) = models::refresh_composer(&mut composer, &dir.join("models.ini")) {
            eprintln!("mage-agent: panel models not read: {e}");
        }
        if let Err(e) = presets::refresh_composer(&mut composer, &dir.join("presets.ini")) {
            eprintln!("mage-agent: panel presets not read: {e}");
        }
    }
    if let (Some(assets), Some(controls)) = (
        assets,
        composer.get_mut("controls").and_then(Value::as_array_mut),
    ) {
        assets::apply(controls, assets);
    }
    without_refresh(&mut composer);
    composer
}

fn base() -> Value {
    let asset_menu = |id: &str, label: &str, title: &str, icon: &str| json!({ "id": id, "kind": "assets", "label": label, "title": title, "icon": icon, "options": [] });
    json!({
        "modes": [{ "id": "image", "label": "Image" }],
        "controls": [
            asset_menu("character", "Character", "Choose Your Character", "user-plus"),
            asset_menu("reference", "Reference", "Choose Your Reference", "shapes"),
            {
                "id": "repo", "kind": "repoFolder", "label": "Save to repository",
                "icon": "git-branch", "defaultFolder": "assets/", "options": []
            }
        ]
    })
}

/// Drops the Desktop-only `refresh` commands from the composer and its controls.
fn without_refresh(composer: &mut Value) {
    if let Some(map) = composer.as_object_mut() {
        map.remove("refresh");
    }
    for control in composer
        .get_mut("controls")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(map) = control.as_object_mut() {
            map.remove("refresh");
        }
    }
}

fn content(composer: &Value) -> String {
    json!({
        "v": VERSION,
        "harness": crate::composer::HARNESS_ID,
        "label": "Mage",
        "composer": composer,
    })
    .to_string()
}

fn fetch_assets(config: &job::Config) -> Result<Vec<Value>, String> {
    let mut cmd = proc::command(&config.mage);
    cmd.args(["assets", "--json"]);
    match proc::run(cmd, None, ASSETS_TIMEOUT) {
        Ok(output) if output.success => assets::parse(&output.stdout),
        Ok(output) => Err(output.failure_text()),
        Err(e) => Err(format!("{}: {e}", config.mage.display())),
    }
}

fn publish(config: &job::Config, content: &str) -> Result<(), String> {
    let event = json!({
        "kind": KIND,
        "tags": [
            ["d", D_TAG],
            ["harness", crate::composer::HARNESS_ID],
            ["alt", "Message-box panel for the Mage agent"]
        ],
        "content": content,
    })
    .to_string();
    let mut cmd = proc::command(&config.buzz);
    cmd.args(["raw", "publish", "--event-json", "-"]);
    match proc::run(cmd, Some(&event), PUBLISH_TIMEOUT) {
        Ok(output) if output.success => Ok(()),
        Ok(output) => Err(output.failure_text()),
        Err(e) => Err(format!("{}: {e}", config.buzz.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODELS: &str = "[mango-v4]\narchitecture=mango\ndisplay=Mango 4\nmedia=image\n\
                          aspect_field=aspect_ratio\naspects=portrait,square\n\
                          aspect_default=portrait\nresolutions=1K,2K\nres_default=1K\n\
                          max_refs=10\nassets=yes\nspeed=slow\n";

    #[test]
    fn the_published_panel_has_menus_and_no_desktop_commands() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("models.ini"), MODELS).unwrap();
        std::fs::write(
            dir.path().join("presets.ini"),
            "[logo]\naspect_ratio = square\n",
        )
        .unwrap();
        let composer = composer(Some(dir.path()), Some(&[]));
        let ids: Vec<&str> = composer["controls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        for id in [
            "model",
            "aspect",
            "res",
            "preset",
            "character",
            "reference",
            "repo",
        ] {
            assert!(ids.contains(&id), "{id} missing from {ids:?}");
        }
        assert!(!composer.to_string().contains("\"refresh\""));
        let content: Value = serde_json::from_str(&content(&composer)).unwrap();
        assert_eq!(content["v"], 1);
        assert_eq!(content["harness"], "mage");
    }

    #[test]
    fn without_ini_files_the_base_panel_is_published() {
        let composer = composer(None, None);
        assert_eq!(composer["modes"][0]["id"], "image");
        assert_eq!(composer["controls"].as_array().unwrap().len(), 3);
    }
}
