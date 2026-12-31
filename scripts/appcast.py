"""Build and verify the single stable Sparkle item for a reviewed MacRes tag."""
import os
import plistlib
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path
from zipfile import ZipFile

RELEASES = "https://github.com/kireal/macres/releases"
ARCHIVE = "MacRes-apple-silicon.zip"
NAMESPACE = "http://www.andymatuschak.org/xml-namespaces/sparkle"
SIGN = "target/sparkle/bin/sign_update"


def version(value):
    if not re.fullmatch(r"(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*)){2}", value):
        raise ValueError("Expected a stable version")
    return tuple(map(int, value.split(".")))


def check_order(current, previous):
    def build(value):
        if not re.fullmatch(r"[1-9][0-9]*", value):
            raise ValueError("Expected a positive integer build number")
        return int(value)

    for field in ("CFBundleIdentifier", "SUPublicEDKey"):
        if field in previous and current[field] != previous[field]:
            raise ValueError(f"Existing installations trust the previous {field}")
    for field, parse in (("CFBundleShortVersionString", version), ("CFBundleVersion", build)):
        if parse(current[field]) <= parse(previous[field]):
            raise ValueError(f"{field} must increase with every release")


def manifest(info, length, url, signature):
    rss = ET.Element("rss", version="2.0", **{"xmlns:sparkle": NAMESPACE})
    channel = ET.SubElement(rss, "channel")
    ET.SubElement(channel, "title").text = "MacRes"
    ET.SubElement(channel, "sparkle:bundleIdentifier").text = info["CFBundleIdentifier"]
    item = ET.SubElement(channel, "item")
    short = info["CFBundleShortVersionString"]
    ET.SubElement(item, "title").text = f"MacRes {short}"
    ET.SubElement(item, "sparkle:version").text = info["CFBundleVersion"]
    ET.SubElement(item, "sparkle:shortVersionString").text = short
    ET.SubElement(item, "sparkle:minimumSystemVersion").text = info["LSMinimumSystemVersion"]
    ET.SubElement(item, "sparkle:hardwareRequirements").text = "arm64"
    ET.SubElement(item, "sparkle:fullReleaseNotesLink").text = f"{RELEASES}/tag/v{short}"
    ET.SubElement(item, "enclosure", url=url, length=str(length),
                  type="application/octet-stream", **{"sparkle:edSignature": signature})
    return ET.tostring(rss, encoding="utf-8", xml_declaration=True) + b"\n"


def sign(archive, info, url, private):
    # Neither arguments nor the signing tool's environment carry key material.
    def sparkle(*args):
        result = subprocess.run([SIGN, "--ed-key-file", "-", *args], input=private,
                                capture_output=True, check=True)
        return result.stdout.decode().strip()

    signature = sparkle("-p", archive)
    sparkle("--verify", archive, signature)
    body = manifest(info, archive.stat().st_size, url, signature)
    with tempfile.TemporaryDirectory() as tmp:
        feed = Path(tmp) / "appcast.xml"
        feed.write_bytes(body)
        sparkle("--disable-signing-warning", feed)
        sparkle("--verify", feed)
        data = feed.read_bytes()
        if not data.startswith(body):
            raise ValueError("Unexpected changes to signed feed")
        # Check both signatures independently using the app's public key.
        subprocess.run(["swift", "scripts/verify-update.swift", info["SUPublicEDKey"],
                        archive, signature, feed], check=True)
        return data


def release(tag, latest):
    private = os.environ.pop("SPARKLE_PRIVATE_KEY").encode()
    if not re.fullmatch(rb"[A-Za-z0-9+/]{43}=", private):
        raise ValueError("Expected the exported Sparkle key")
    info = plistlib.loads(Path("native/Info.plist").read_bytes())
    info.update(plistlib.loads(Path("native/Updates.plist").read_bytes()))
    if tag != "v" + info["CFBundleShortVersionString"] or not latest.startswith("v"):
        raise ValueError("Unexpected tag")
    version(latest[1:])
    ref = f"refs/tags/{latest}"
    previous = plistlib.loads(subprocess.check_output(["git", "show", f"{ref}:native/Info.plist"]))
    if latest != "v" + previous["CFBundleShortVersionString"]:
        raise ValueError("Previous release version does not match its tag")
    # Releases through 0.6.2 have no update settings.
    if subprocess.check_output(["git", "ls-tree", "--name-only", ref, "--", "native/Updates.plist"]):
        previous.update(plistlib.loads(subprocess.check_output(["git", "show", f"{ref}:native/Updates.plist"])))
    check_order(info, previous)
    archive = Path("dist") / ARCHIVE
    with ZipFile(archive) as package:
        packaged = plistlib.loads(package.read("MacRes.app/Contents/Info.plist"))
    if packaged != info or info["SUFeedURL"] != f"{RELEASES}/latest/download/appcast.xml":
        raise ValueError("Packaged update settings differ from the reviewed source")
    url = f"{RELEASES}/download/{tag}/{ARCHIVE}"
    archive.with_name("appcast.xml").write_bytes(sign(archive, info, url, private))


if __name__ == "__main__":
    release(*sys.argv[1:])
