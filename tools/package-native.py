"""Build native test packages. No upload or publication. Python 3.11+."""
from pathlib import Path
import hashlib, json, os, platform, shutil, struct, subprocess, sys, tempfile, tomllib

root = Path(__file__).resolve().parents[1]
os.chdir(root)
version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
system = {"win32":"win", "linux":"linux", "darwin":"osx"}[sys.platform]
arch = {"amd64":"x64","x86_64":"x64","aarch64":"arm64","arm64":"arm64"}[platform.machine().lower()]
native = f"{system}-{arch}"
prepare = len(sys.argv)==5 and sys.argv[2]=="--prepare"
if (len(sys.argv)!=2 and not prepare) or sys.argv[1] not in {f"{system}-x64",f"{system}-arm64"}:
    raise SystemExit(f"Use a {system} package name for this host.")
channel = sys.argv[1]
cross = native != channel
triple = {"linux-arm64":"aarch64-unknown-linux-gnu","linux-x64":"x86_64-unknown-linux-gnu",
          "osx-x64":"x86_64-apple-darwin","osx-arm64":"aarch64-apple-darwin",
          "win-x64":"x86_64-pc-windows-msvc","win-arm64":"aarch64-pc-windows-msvc"}[channel]
if cross and system=="linux":
    prefix = triple.replace("-unknown","")
    for tool, name in (("CC","gcc"),("CXX","g++"),("AR","ar")):
        os.environ.setdefault(tool+"_"+triple.replace("-","_"), prefix+"-"+name)
    os.environ.setdefault("CARGO_TARGET_"+triple.upper().replace("-","_")+"_LINKER", prefix+"-gcc")
    if not shutil.which(prefix+"-gcc") or not os.environ.get("PKG_CONFIG_LIBDIR"):
        raise SystemExit(f"Install the {prefix} cross tools and set PKG_CONFIG_LIBDIR to target ALSA metadata.")
    os.environ.pop("PKG_CONFIG_PATH",None)
    os.environ.pop("LIBRARY_PATH",None)
    os.environ["PKG_CONFIG_ALLOW_CROSS"]="1"

exe = ".exe" if system == "win" else ""
app = "ritsu-desktop" + exe
target = Path(os.environ.get("CARGO_TARGET_DIR","target")).resolve()
target.mkdir(parents=True, exist_ok=True)
output = root / "builds" / f"Test-{version}-{channel}"
if prepare:
    output = root / sys.argv[4]
    output.mkdir(parents=True)
elif output.exists():
    output = Path(tempfile.mkdtemp(prefix=output.name+"-",dir=output.parent))
else:
    output.mkdir(parents=True)

def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)

def icon(directory):
    ico = Path("tools/ritsu.ico")
    if system == "win":
        return ico
    data = ico.read_bytes()
    # Read the existing 256px PNG embedded in the project icon.
    for i in range(struct.unpack_from("<H",data,4)[0]):
        width, height, size, offset = struct.unpack_from("<BB6xII",data,6+i*16)
        buf = data[offset:offset+size]
        if width == height == 0 and buf.startswith(b"\x89PNG"):
            break
    else:
        raise ValueError("Missing embedded PNG")
    png = directory/"ritsu.png"
    png.write_bytes(buf)
    if system=="linux":
        return png
    icons = directory/"ritsu.iconset"
    icons.mkdir()
    for px in (16,32,128,256,512):
        for factor, suffix in [(1,""),(2,"@2x")]:
            run("sips","-z",str(px*factor),str(px*factor),png,"--out",icons/f"icon_{px}x{px}{suffix}.png")
    run("iconutil","-c","icns",icons)
    return directory/"ritsu.icns"

with tempfile.TemporaryDirectory(dir=target) as tmp:
    scratch = Path(tmp)
    stage = scratch / "stage"
    stage.mkdir()
    if prepare:
        os.environ["RITSU_UPDATE_PUBLIC_HEX"] = bytes.fromhex(sys.argv[3]).hex()
    else:
        # Local test trust only. No private key leaves the temporary folder.
        key = scratch / "test.pem"
        run("openssl","genrsa","-out",key,"3072")
        pub = run("openssl","rsa","-in",key,"-RSAPublicKey_out","-outform","DER",capture_output=True).stdout
        os.environ["RITSU_UPDATE_PUBLIC_HEX"] = pub.hex()
    run("cargo","build","--locked","--release","-p","ritsu-desktop",*(["--target",triple] if cross else []))
    binary = (target/triple if cross else target)/"release"/app
    shutil.copy2(binary,stage/app)
    run("dotnet","publish","tools/lazer/Ritsu.Lazer.csproj","-c","Release","-r",channel,
        "--self-contained","true","-p:DebugType=None","-p:DebugSymbols=false",
        "--artifacts-path",target/"reader", "-o",stage/"lazer")
    helper = stage/"lazer"/("Ritsu.Lazer"+exe)
    if not helper.is_file():
        raise ValueError("Missing reader")
    helper.chmod(0o755)
    shutil.copy2("crates/client/assets/menu/LICENCE.txt",stage/"LICENCE-menu.txt")
    for item in ["README.md","CHANGELOG.md","ROADMAP.md","Cargo.lock","docs/LICENCE-ppy.txt","docs/rendering.md",
                 "vendor/egui-wgpu/LICENSE.APACHE","vendor/egui-wgpu/NOTICE","crates/framework/assets/Lucide-ISC.txt",
                 "crates/framework/assets/fonts/Nunito-OFL.txt","crates/framework/assets/fonts/NotoSansJP-OFL.txt"]:
        shutil.copy2(item,stage)
    run("vpk","pack","--runtime",channel,"-u","RitsuDesktop","-v",version,"-p",stage,"-e",app,
        "-o",output,"--packTitle","Ritsu","--packAuthors","Ritsuniverse","--icon",icon(scratch),
        "--channel",channel,"--delta","None")
    feed = output/f"RitsuDesktop-{channel}.json"
    shutil.copyfile(output/f"releases.{channel}.json",feed)
    asset, = json.loads(feed.read_bytes())["Assets"]
    if asset["Type"]!="Full" or asset["PackageId"]!="RitsuDesktop" or asset["Version"]!=version or asset["FileName"]!=f"RitsuDesktop-{version}-{channel}-full.nupkg":
        raise ValueError("Wrong update target")
    with (output/asset["FileName"]).open("rb") as f:
        if hashlib.file_digest(f,"sha256").hexdigest().lower()!=asset["SHA256"].lower():
            raise ValueError("Package hash mismatch")
    if prepare:
        sys.exit(0)
    sig = str(feed)+".sig"
    run("openssl","dgst","-sha256","-sign",key,"-out",sig,feed)
    run("openssl","dgst","-sha256","-prverify",key,"-signature",sig,feed)
    print("Test package:",output)
    if cross:
        print("Run native smoke tests on",channel,"before distribution.")
        sys.exit(0)
    os.environ["RITSU_TEST_RELEASE"] = str(output)
    run("cargo","test","--release","--locked","-p","ritsu-desktop","--bin","ritsu-desktop","--",
        "updates::tests::","--skip","updates::tests::public_channel","--include-ignored","--test-threads=1")
