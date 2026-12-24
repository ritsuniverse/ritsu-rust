use super::*;
use reqwest::{blocking::Client, redirect::Policy, Url};
use std::io::{Read, Seek};
const SOURCE: &str = "https://github.com/OliBomby/Mapperatorinator/archive/refs/heads/main.zip";
// MapperatorinatorRunner replaces the git dependency with OliBomby's own archive.
const SLIDER: &str = "https://github.com/OliBomby/slider/archive/refs/heads/master.zip";
const FFMPEG:&str="https://github.com/BtbN/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip";
fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && match url.host_str() {
            Some("github.com") => {
                [SOURCE, SLIDER, FFMPEG].contains(&url.as_str())
                    || url
                        .path()
                        .starts_with("/BtbN/FFmpeg-Builds/releases/download/")
            }
            Some("codeload.github.com") => [
                "/OliBomby/Mapperatorinator/zip/refs/heads/main",
                "/OliBomby/slider/zip/refs/heads/master",
            ]
            .contains(&url.path()),
            Some("release-assets.githubusercontent.com") => {
                url.path().starts_with("/github-production-release-asset/")
            }
            _ => false,
        }
}
fn download(url: &str, dest: &Path, task: &Task) -> Result<()> {
    if ![SOURCE, SLIDER, FFMPEG].contains(&url) {
        return Err("Unsupported source".into());
    }
    let client = Client::builder()
        .https_only(true)
        .no_proxy()
        .timeout(Duration::from_secs(1800))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() <= 5 && allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(err)?;
    let mut response = client.get(url).send().map_err(err)?;
    if !response.status().is_success() {
        return Err(format!("Download failed · {}", response.status()));
    }
    let mut archive = tempfile::tempfile().map_err(err)?;
    let mut buffer = [0; 65536];
    let mut bytes = 0;
    loop {
        task.check()?;
        let n = response.read(&mut buffer).map_err(err)?;
        if n == 0 {
            break;
        }
        bytes += n;
        if bytes > 512 << 20 {
            return Err("Download exceeds 512 MiB".into());
        }
        std::io::Write::write_all(&mut archive, &buffer[..n]).map_err(err)?;
    }
    archive.rewind().map_err(err)?;
    extract(archive, dest, url == FFMPEG, task)
}
fn extract(file: fs::File, dest: &Path, ffmpeg: bool, task: &Task) -> Result<()> {
    let mut archive = zip::ZipArchive::new(file).map_err(err)?;
    if archive.len() > 20000 {
        return Err("Too many files".into());
    }
    let mut remaining = 1_u64 << 30;
    for i in 0..archive.len() {
        task.check()?;
        let mut file = archive.by_index(i).map_err(err)?;
        if file.is_dir() {
            continue;
        }
        let full = file.enclosed_name().ok_or("Unsafe archive path")?;
        let mut components = full.components();
        components.next();
        let relative = components.as_path();
        if ffmpeg
            && relative != Path::new("bin/ffmpeg.exe")
            && relative != Path::new("bin/ffprobe.exe")
        {
            continue;
        }
        let name = file.name().map_err(err)?;
        if relative.as_os_str().is_empty()
            || file.is_symlink()
            || name.contains([':', '\\'])
            || name
                .split('/')
                .any(|s| s == ".." || s.ends_with(['.', ' ']))
        {
            return Err("Invalid archive entry".into());
        }
        let path = dest.join(relative);
        fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
        let mut out = fs::File::create_new(path).map_err(err)?;
        let written = std::io::copy(&mut (&mut file).take(remaining + 1), &mut out).map_err(err)?;
        remaining = remaining
            .checked_sub(written)
            .ok_or("Unpacked setup exceeds 1 GiB")?;
    }
    Ok(())
}
fn requirements(text: &str) -> Result<Vec<&str>> {
    let mut specs = Vec::new();
    for line in text.lines() {
        let spec = line.split('#').next().unwrap().trim();
        if spec.is_empty() || spec.starts_with("slider @") {
            continue;
        }
        // No pip directives, direct references, nested files, paths or environment expansion.
        if !spec.starts_with(|c: char| c.is_ascii_alphanumeric())
            || !spec
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " ._-[]<>=!~,*+;'\"".contains(c))
            || spec.contains("..")
        {
            return Err("Unsupported dependency in requirements.txt".into());
        }
        specs.push(spec);
    }
    Ok(specs)
}
pub(super) fn install(root: &Path, task: &Task) -> Result<()> {
    task.step("Checking Python 3.10…")?;
    fs::create_dir_all(root).map_err(err)?;
    if !local(root) || root.join("current").exists() {
        return Err("Invalid or occupied installation directory".into());
    }
    let stage = tempfile::Builder::new()
        .prefix("install-")
        .tempdir_in(root)
        .map_err(err)?;
    let base = stage.path();
    let mut python = command(
        Path::new(if cfg!(windows) {
            "py.exe"
        } else {
            "python3.10"
        }),
        base,
        false,
    )?;
    if cfg!(windows) {
        python.arg("-3.10");
    }
    task.execute(
        python.args(["-I", "-m", "venv", ".venv"]),
        base,
        "Creating environment · requires Python 3.10 and the Python launcher",
    )?;
    let py = base.join(PYTHON);
    task.step("Downloading Mapperatorinator…")?;
    download(SOURCE, base, task)?;
    if !base.join("inference.py").is_file() {
        return Err("Missing inference.py".into());
    }
    let text = fs::read_to_string(base.join("requirements.txt")).map_err(err)?;
    let specs = requirements(&text)?;
    if cfg!(windows) {
        task.step("Downloading ffmpeg…")?;
        download(FFMPEG, base, task)?;
    }
    let exe = if cfg!(windows) {
        base.join("bin/ffmpeg.exe")
    } else {
        PathBuf::from("ffmpeg")
    };
    task.execute(
        command(&exe, base, false)?.arg("-version"),
        base,
        "Checking ffmpeg",
    )?;
    task.step("Downloading OliBomby's slider dependency…")?;
    download(SLIDER, &base.join("slider-src"), task)?;
    let pip = |args: &[&str], label| {
        task.execute(
            command(&py, base, false)?
                .args(["-I", "-m", "pip", "install", "--no-cache-dir"])
                .args(args),
            base,
            label,
        )
    };
    pip(&["--upgrade", "pip"], "Preparing pip")?;
    pip(
        &[
            "torch",
            "torchaudio",
            "--index-url",
            "https://download.pytorch.org/whl/cpu",
        ],
        "Installing PyTorch · CPU",
    )?;
    pip(&["./slider-src"], "Installing slider")?;
    pip(&specs, "Installing Mapperatorinator dependencies from PyPI")?;
    task.execute(
        command(&py, base, false)?.args(["-I", "-m", "pip", "check"]),
        base,
        "Checking Python packages",
    )?;
    task.execute(
        command(&py, base, false)?.args(["inference.py", "--help"]),
        base,
        "Checking Mapperatorinator",
    )?;
    task.check()?;
    // Venv scripts contain absolute paths. Publish a pointer without moving the environment.
    let mut current = tempfile::NamedTempFile::new_in(root).map_err(err)?;
    std::io::Write::write_all(
        &mut current,
        base.file_name().unwrap().to_string_lossy().as_bytes(),
    )
    .map_err(err)?;
    current
        .persist_noclobber(root.join("current"))
        .map_err(err)?;
    let _ = stage.keep();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_sources_and_requirements() {
        for url in [SOURCE, SLIDER, FFMPEG] {
            assert!(allowed(&Url::parse(url).unwrap()));
        }
        for url in [
            "https://github.com.evil/OliBomby/Mapperatorinator/",
            "http://github.com/OliBomby/Mapperatorinator/archive/refs/heads/main.zip",
            "https://github.com/BtbN/other",
            "https://codeload.github.com/other/zip/refs/heads/main",
        ] {
            assert!(!allowed(&Url::parse(url).unwrap()));
        }
        assert_eq!(
            requirements("# test\nslider @ git+https://example.test\nfoo>=1.2\n").unwrap(),
            ["foo>=1.2"]
        );
        for bad in [
            "-r file",
            "--extra-index-url https://example.test",
            "lib @ git+https://example.test",
            "../lib",
            "file:/tmp/file",
        ] {
            assert!(requirements(bad).is_err());
        }
    }
    #[test]
    fn archive_cannot_escape_staging() {
        use super::super::tests::{archive, task};
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("stage");
        assert!(extract(archive("src/../other"), &dest, false, &task()).is_err());
        assert!(!root.path().join("other").exists());
        extract(archive("src/inference.py"), &dest, false, &task()).unwrap();
        assert!(dest.join("inference.py").is_file());
    }
}
