//! Only the installer build embeds a public key. Authenticate the feed before
//! Velopack sees paths or versions, then check the package (including cache hits).
use reqwest::blocking::Client;
use ring::signature::{UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    sync::mpsc,
    time::Duration,
};
use velopack::{
    locator, sources::FileSource, UpdateCheck, UpdateInfo, UpdateManager, VelopackAsset,
};

const ID: &str = "RitsuDesktop";
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
const CHANNEL: &str = "win-x64";
#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
const CHANNEL: &str = "win-arm64";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const CHANNEL: &str = "linux-x64";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const CHANNEL: &str = "linux-arm64";
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const CHANNEL: &str = "osx-x64";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const CHANNEL: &str = "osx-arm64";
fn feed_name() -> String {
    format!("releases.{CHANNEL}.json")
}
const UPDATES: &str = "https://raw.githubusercontent.com/ritsuniverse/ritsu-rust/updates";
fn channel_url() -> String {
    let (os, arch) = CHANNEL.split_once('-').unwrap();
    let folder = match os {
        "win" => "windows",
        "osx" => "macos",
        other => other,
    };
    format!("{UPDATES}/{folder}/{arch}")
}

#[derive(serde::Deserialize)]
struct SignedFeed {
    feed: String,
    signature: Vec<u8>,
}

fn read_signed_feed(key: &str, data: &[u8]) -> Result<Vec<u8>> {
    let signed: SignedFeed = serde_json::from_slice(data)?;
    let bytes = signed.feed.into_bytes();
    verify_feed(key, &bytes, &signed.signature)?;
    Ok(bytes)
}

const KEY: Option<&str> = option_env!("RITSU_UPDATE_PUBLIC_HEX");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn init() {
    // Velopack also enables aws-lc. Keep the existing TLS provider.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    if KEY.is_some() {
        velopack::VelopackApp::build()
            .set_auto_apply_on_startup(false)
            .run();
    }
}

fn verify_feed(hex: &str, feed: &[u8], signature: &[u8]) -> Result<()> {
    if !hex.is_ascii() || !hex.len().is_multiple_of(2) {
        return Err("invalid key".into());
    }
    let key = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key)
        .verify(feed, signature)
        .map_err(|_| "invalid update signature".into())
}

fn valid(asset: &VelopackAsset, current: &Version) -> bool {
    asset.PackageId == ID
        && asset.Type.eq_ignore_ascii_case("full")
        && Version::parse(&asset.Version)
            .is_ok_and(|v| v.pre.is_empty() && v.build.is_empty() && v > *current)
        && asset.FileName == format!("{ID}-{}-{CHANNEL}-full.nupkg", asset.Version)
        && asset
            .FileName
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        && (1..=1024 * 1024 * 1024).contains(&asset.Size)
        && asset.SHA256.len() == 64
        && asset.SHA256.bytes().all(|b| b.is_ascii_hexdigit())
}

fn verify_file(path: &Path, asset: &VelopackAsset) -> Result<()> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    if io::copy(&mut file, &mut hash)? != asset.Size
        || !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&asset.SHA256)
    {
        return Err("invalid update package".into());
    }
    Ok(())
}

struct Ready {
    manager: UpdateManager,
    info: Box<UpdateInfo>,
}

// Velopack skips existing packages. Replace a damaged cache entry only
// after a complete replacement has passed the signed feed's checks.
fn stage_verified(
    manager: &UpdateManager,
    info: &UpdateInfo,
    source: &Path,
    cached: &Path,
) -> Result<()> {
    let asset = &info.TargetFullRelease;
    verify_file(source, asset)?;
    if cached.exists() && verify_file(cached, asset).is_err() {
        let quarantine =
            tempfile::tempdir_in(cached.parent().ok_or("missing packages directory")?)?;
        fs::rename(cached, quarantine.path().join("invalid"))?;
    }
    manager.download_updates(info, None)?;
    verify_file(cached, asset)
}

fn download_feed(client: &Client, key: &str) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    client
        .get(format!("{}.json", channel_url()))
        .timeout(Duration::from_secs(20))
        .send()?
        .error_for_status()?
        .take(1024 * 1024)
        .read_to_end(&mut data)?;
    read_signed_feed(key, &data)
}

// Called only after checking the signed asset name, version and size.
fn download_package(client: &Client, asset: &VelopackAsset, path: &Path) -> Result<()> {
    io::copy(
        &mut client
            .get(format!("{}/{}", channel_url(), asset.FileName))
            .send()?
            .error_for_status()?
            .take(asset.Size + 1),
        &mut fs::File::create(path)?,
    )?;
    Ok(())
}

fn check(key: &str) -> Result<Option<Ready>> {
    let loc = locator::auto_locate_app_manifest(locator::LocationContext::FromCurrentExe)?;
    if (cfg!(windows) && loc.get_is_portable())
        || loc.get_manifest_id() != ID
        || loc.get_manifest_channel() != CHANNEL
    {
        return Ok(None);
    }
    let stage = tempfile::tempdir()?;
    let manager = UpdateManager::new(FileSource::new(stage.path()), None, None)?;
    let client = Client::builder()
        .https_only(true)
        .user_agent("RitsuDesktop")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(300))
        .build()?;
    let feed = download_feed(&client, key)?;
    fs::write(stage.path().join(feed_name()), feed)?;
    let UpdateCheck::UpdateAvailable(info) = manager.check_for_updates()? else {
        return Ok(None);
    };
    let asset = &info.TargetFullRelease;
    if !valid(asset, &manager.get_current_version())
        || info.IsDowngrade
        || !info.DeltasToTarget.is_empty()
    {
        return Err("unexpected release".into());
    }
    let cached = loc.get_packages_dir().join(&asset.FileName);
    if verify_file(&cached, asset).is_err() {
        let path = stage.path().join(&asset.FileName);
        download_package(&client, asset, &path)?;
        stage_verified(&manager, &info, &path, &cached)?;
    }
    Ok(Some(Ready { manager, info }))
}

pub fn start() -> impl FnMut(&egui::Context, &mut super::App) {
    use std::time::Instant;
    let (send, recv) = mpsc::channel();
    let mut due = Instant::now();
    let mut busy = false;
    let mut manual = false;
    let mut ready = None;
    let mut remind = false;
    move |ctx, app| {
        use ritsu_lang::tr;
        let Some(key) = KEY else { return };
        let home = app.screen == super::Screen::Select
            && app.ui.is_home()
            && !app.ui.settings_open()
            && app.editor.is_none()
            && app.playtest.is_none()
            && app.launch.is_none();
        if std::mem::take(&mut app.update_requested) {
            manual = true;
            remind = true;
            if ready.is_some() {
                app.ui.settings_message(tr("updates.home").into());
                manual = false;
            } else {
                app.ui.settings_message(tr("updates.checking").into());
            }
        }
        if !busy
            && ready.is_none()
            && (manual || (home && app.settings.auto_updates && Instant::now() >= due))
        {
            let tx = send.clone();
            busy = std::thread::Builder::new()
                .name("updates".into())
                .spawn(move || {
                    let _ = tx.send(check(key).map_err(|e| e.to_string()));
                })
                .is_ok();
            due = Instant::now() + Duration::from_secs(900);
            if !busy && manual {
                app.ui.settings_message(tr("updates.error").into());
                manual = false;
            }
        }
        if let Ok(result) = recv.try_recv() {
            busy = false;
            if manual {
                app.ui.settings_message(
                    tr(match &result {
                        Ok(Some(_)) => "updates.home",
                        Ok(None) => "updates.current",
                        Err(_) => "updates.error",
                    })
                    .into(),
                );
            }
            manual = false;
            ready = result.ok().flatten();
        }
        let restart = app.ui.take_update_restart();
        let Some(update) = ready.as_ref() else { return };
        if !home {
            remind |= restart;
            return;
        }
        if !restart {
            app.ui.update_ready(
                &update.info.TargetFullRelease.Version,
                std::mem::take(&mut remind),
            );
            return;
        }
        if update
            .manager
            .wait_exit_then_apply_updates(update.info.as_ref(), true, true, Vec::<String>::new())
            .is_ok()
        {
            ready = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            app.ui.warn(tr("updates.failed").into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsigned_channel() {
        assert!(read_signed_feed("abcd", br#"{"feed":"{}","signature":[]}"#).is_err());
        assert!(read_signed_feed("abcd", br#"{"Assets":[]}"#).is_err());
        #[cfg(all(windows, target_arch = "x86_64"))]
        assert_eq!(channel_url(), format!("{UPDATES}/windows/x64"));
    }

    #[test]
    #[ignore = "requires a signed installer output directory"]
    fn signed_release() -> Result<()> {
        let dir = std::path::PathBuf::from(std::env::var("RITSU_TEST_RELEASE")?);
        let key = KEY.ok_or("build test with the release public key")?;
        let mut bytes = fs::read(dir.join(format!("{ID}-{CHANNEL}.json")))?;
        let signature = fs::read(dir.join(format!("{ID}-{CHANNEL}.json.sig")))?;
        verify_feed(key, &bytes, &signature)?;
        let mut signed = serde_json::json!({
            "feed":std::str::from_utf8(&bytes)?, "signature":signature
        });
        assert_eq!(read_signed_feed(key, &serde_json::to_vec(&signed)?)?, bytes);
        signed["feed"] = serde_json::json!("{}");
        assert!(read_signed_feed(key, &serde_json::to_vec(&signed)?).is_err());
        let feed: velopack::VelopackAssetFeed = serde_json::from_slice(&bytes)?;
        bytes.push(b' ');
        assert!(verify_feed(key, &bytes, &signature).is_err());
        assert_eq!(feed.Assets.len(), 1);
        let asset = &feed.Assets[0];
        assert!(valid(asset, &Version::new(0, 0, 0)));
        verify_file(&dir.join(&asset.FileName), asset)?;
        #[cfg(windows)]
        {
            bytes.pop();
            check_transfer(&dir, asset, &bytes)?;
        }
        Ok(())
    }

    #[cfg(windows)]
    fn check_transfer(dir: &Path, asset: &VelopackAsset, bytes: &[u8]) -> Result<()> {
        let root = tempfile::tempdir()?;
        let cfg = locator::create_config_from_root_dir(root.path());
        fs::create_dir(&cfg.CurrentBinaryDir)?;
        fs::create_dir(&cfg.PackagesDir)?;
        // Detection requires this file. This test never executes the installer.
        fs::write(&cfg.UpdateExePath, [])?;
        let source = tempfile::tempdir()?;
        fs::write(source.path().join(feed_name()), bytes)?;
        fs::copy(
            dir.join(&asset.FileName),
            source.path().join(&asset.FileName),
        )?;
        fs::write(
            &cfg.ManifestPath,
            format!(
                r#"<package><metadata><id>RitsuDesktop</id><version>0.0.1</version><channel>{CHANNEL}</channel><mainExe>ritsu-desktop.exe</mainExe></metadata></package>"#
            ),
        )?;
        let manager = UpdateManager::new(FileSource::new(source.path()), None, Some(cfg.clone()))?;
        let UpdateCheck::UpdateAvailable(info) = manager.check_for_updates()? else {
            panic!("expected a newer release")
        };
        let cached = cfg.PackagesDir.join(&asset.FileName);
        let full = source.path().join(&asset.FileName);
        fs::write(cached.with_extension("partial"), b"interrupted")?;
        stage_verified(&manager, &info, &full, &cached)?;
        fs::write(&cached, b"incomplete")?;
        stage_verified(&manager, &info, &full, &cached)?;
        verify_file(&cached, asset)
    }

    #[test]
    #[ignore = "contact the published updates branch only on explicit request"]
    fn public_channel() -> Result<()> {
        init();
        let client = Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(300))
            .build()?;
        let bytes = download_feed(&client, KEY.ok_or("missing release key")?)?;
        let feed: velopack::VelopackAssetFeed = serde_json::from_slice(&bytes)?;
        assert_eq!(feed.Assets.len(), 1);
        let asset = &feed.Assets[0];
        assert_eq!(asset.Version, env!("CARGO_PKG_VERSION"));
        assert!(valid(asset, &Version::new(0, 0, 0)));
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(&asset.FileName);
        download_package(&client, asset, &path)?;
        verify_file(&path, asset)
    }

    #[test]
    fn release_policy_and_cached_package() {
        let v = Version::new(1, 0, 0);
        let mut a: VelopackAsset = serde_json::from_value(serde_json::json!({
            "PackageId":ID,"Version":"1.0.1","Type":"Full","FileName":format!("{ID}-1.0.1-{CHANNEL}-full.nupkg"),
            "SHA256":format!("{:x}",Sha256::digest(b"abc")), "SHA1":"","Size":3,"NotesMarkdown":"","NotesHtml":""
        })).unwrap();
        assert!(valid(&a, &v));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(&a.FileName);
        fs::write(&path, b"abc").unwrap();
        assert!(verify_file(&path, &a).is_ok());
        fs::write(&path, b"abd").unwrap();
        assert!(verify_file(&path, &a).is_err());
        for ver in ["1.0.0", "0.9.0", "2.0.0-beta", "latest"] {
            a.Version = ver.into();
            assert!(!valid(&a, &v));
        }
        a.Version = "1.0.2".into();
        a.FileName = format!(
            "{ID}-1.0.2-{}-full.nupkg",
            if CHANNEL == "linux-x64" {
                "win-x64"
            } else {
                "linux-x64"
            }
        );
        assert!(!valid(&a, &v));
        a.FileName = "RitsuDesktop-../../evil-full.nupkg".into();
        assert!(!valid(&a, &v));
        assert!(verify_feed("abcd", b"feed", b"invalid").is_err());
    }
}
