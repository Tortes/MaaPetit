#[tauri::command]
pub async fn install_mac_update(
    app: tauri::AppHandle,
    version: String,
    state: tauri::State<'_, std::sync::Arc<maapetit_maa::MaaState>>,
) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("macOS only".into());
    }
    if !maapetit_maa::try_begin_update_install(&state)? {
        return Err("Stop active tasks before updating.".into());
    }
    let result = tauri::async_runtime::spawn_blocking(move || prepare(&version))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
    if result.is_err() {
        maapetit_maa::end_update_install(&state)?;
    } else {
        app.exit(0);
    }
    result
}

fn newer(current: &str, requested: &str) -> Result<semver::Version, String> {
    let parse =
        |s: &str| semver::Version::parse(s.trim_start_matches('v')).map_err(|e| e.to_string());
    let next = parse(requested)?;
    if !next.build.is_empty() || next <= parse(current)? {
        return Err("Expected a newer release".into());
    }
    Ok(next)
}

fn prepare(requested: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if !exe.ends_with("MaaPetit.app/Contents/MacOS/MaaPetit")
        || exe.starts_with("/Volumes")
        || exe
            .components()
            .any(|c| c.as_os_str() == "AppTranslocation")
    {
        return Err("Install MaaPetit.app in Applications first.".into());
    }
    let app = exe.ancestors().nth(3).unwrap();
    let bytes = std::fs::read(app.join("Contents/Resources/runtime/interface.json"))
        .map_err(|e| e.to_string())?;
    let current: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let version = newer(current["version"].as_str().unwrap_or_default(), requested)?;
    let url =
        format!("https://api.github.com/repos/architect9331/MaaPetit/releases/tags/v{version}");
    let response = std::process::Command::new("/usr/bin/curl")
        .args(["-q", "-fsS", "--max-time", "30", &url])
        .output()
        .map_err(|e| e.to_string())?;
    if !response.status.success() {
        return Err(String::from_utf8_lossy(&response.stderr).into_owned());
    }
    let release: serde_json::Value =
        serde_json::from_slice(&response.stdout).map_err(|e| e.to_string())?;
    let name = format!("MaaPetit-v{version}-macos-aarch64.dmg");
    let digest = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"] == name)
        .and_then(|a| a["digest"].as_str())
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("No verified macOS DMG available for this release.")?;
    let output = std::process::Command::new("/bin/bash")
        .args([
            "--noprofile",
            "--norc",
            "-c",
            include_str!("mac_update.sh"),
            "update",
        ])
        .arg(app)
        .arg(version.to_string())
        .arg(digest)
        .arg(std::process::id().to_string())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Update failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

#[test]
fn only_newer_releases() {
    assert!(newer("0.2.6-beta.9", "v0.2.6").is_ok());
    for v in ["v0.2.6", "0.2.5", "../bad", "0.2.7+local"] {
        assert!(newer("0.2.6", v).is_err());
    }
}
