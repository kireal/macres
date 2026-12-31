"""Check packaging and signatures with a throwaway key. --install needs a Mac desktop."""
import argparse
import functools
import http.server
import os
from pathlib import Path
import plistlib
import shutil
import sqlite3
import subprocess
import tempfile
import threading
import time
import uuid
import xml.etree.ElementTree as ET

import appcast


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def check_feed(directory, info, key, url):
    archive = directory / appcast.ARCHIVE
    feed = directory / "appcast.xml"
    data = appcast.sign(archive, info, url, key)
    feed.write_bytes(data)
    channel = ET.fromstring(data).find("channel")
    ns = "{" + appcast.NAMESPACE + "}"
    assert channel.findtext(ns + "bundleIdentifier") == info["CFBundleIdentifier"]
    item = channel.find("item")
    for name, field in [("version", "CFBundleVersion"), ("shortVersionString", "CFBundleShortVersionString"),
                        ("minimumSystemVersion", "LSMinimumSystemVersion")]:
        assert item.findtext(ns + name) == info[field]
    entry = item.find("enclosure")
    assert entry.get("url") == url and int(entry.get("length")) == archive.stat().st_size
    signature = entry.get(ns + "edSignature")
    verify = ["swift", "scripts/verify-update.swift", info["SUPublicEDKey"], archive, signature, feed]
    run(*verify)
    feed.write_bytes(data.replace(b"<title>MacRes", b"<title>BadApp"))
    assert subprocess.run(verify, capture_output=True).returncode != 0
    feed.write_bytes(data)
    length = archive.stat().st_size
    with archive.open("ab") as file:
        file.write(b"!")
    assert subprocess.run(verify, capture_output=True).returncode != 0
    os.truncate(archive, length)
    verify[2] = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
    assert subprocess.run(verify, capture_output=True).returncode != 0


def exercise_install(root, app, server, identifier, owner_first):
    # Never serve the home, the running app, or the key.
    threading.Thread(target=server.serve_forever, daemon=True).start()
    home = root / "home"
    home.mkdir()
    env = {"HOME": str(home), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "TMPDIR": str(root)}
    binary = app / "Contents/MacOS/MacRes"
    process = subprocess.Popen([binary], env=env)
    second = None

    def quit_copy(child):
        run("swift", "-e", """
import AppKit
guard let app = NSRunningApplication(processIdentifier: Int32(CommandLine.arguments[1])!),
      app.bundleIdentifier == CommandLine.arguments[2], app.terminate() else { exit(1) }
""", str(child.pid), identifier)
        assert child.wait(timeout=10) == 0

    def build():
        return plistlib.loads((app / "Contents/Info.plist").read_bytes())["CFBundleVersion"]

    try:
        time.sleep(4)
        assert process.poll() is None
        second = subprocess.Popen([binary, "--view", "settings", "--still"], env=env)
        run("swift", "-e", """
import AppKit
let expected = Set(CommandLine.arguments.dropFirst(2).map { Int32($0)! })
for _ in 0..<80 {
    RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    let apps = NSRunningApplication.runningApplications(withBundleIdentifier: CommandLine.arguments[1])
    guard Set(apps.map({ $0.processIdentifier })) == expected else { continue }
    if apps.allSatisfy({ $0.isHidden }) { exit(0) }
    for app in apps where !app.isHidden { app.hide() }
}
exit(2)
""", identifier, str(process.pid), str(second.pid))
        # The second instance has its own state and cannot consent to a restart.
        time.sleep(3 if owner_first else 33)
        assert process.poll() is None and second.poll() is None
        if owner_first:
            quit_copy(process)
            time.sleep(3)
            assert second.poll() is None and build() == "1"
            quit_copy(second)
            for _ in range(150):
                if app.exists() and build() == "2":
                    break
                time.sleep(.1)
            assert build() == "2" and not (root / "restarted").exists()
        else:
            start = time.monotonic()
            quit_copy(second)
            assert process.wait(timeout=85) == 0
            elapsed = time.monotonic() - start
            assert elapsed >= 30, f"Restarted after only {elapsed:.1f}s alone"
            for _ in range(150):
                if (root / "restarted").exists():
                    break
                time.sleep(.1)
            assert (root / "restarted").read_text() == "ok"
        run("codesign", "--verify", "--strict", "--deep", app)
        profile = home / "Library/Application Support/MacRes"
        assert not (profile / "IPC/viewer").exists()
        database = (profile / "History/swarm.sqlite3").as_uri()
        with sqlite3.connect(database + "?immutable=1", uri=True) as history:
            assert history.execute("PRAGMA integrity_check").fetchone() == ("ok",)
            runs = history.execute("SELECT ended_ms FROM runs").fetchall()
            assert runs and all(end is not None for end, in runs)
    finally:
        for child in (second, process):
            if child is not None and child.poll() is None:
                child.terminate()
                child.wait(timeout=5)
        server.shutdown()
        for domain in [identifier, identifier + ".Updater"]:
            subprocess.run(["defaults", "delete", domain], capture_output=True)


def check(root, install, owner_first):
    release = plistlib.loads(Path("native/Updates.plist").read_bytes())
    base = plistlib.loads(Path("native/Info.plist").read_bytes())
    assert release["SUFeedURL"] == appcast.RELEASES + "/latest/download/appcast.xml"
    assert all(release[k] is True for k in ("SUEnableAutomaticChecks", "SURequireSignedFeed", "SURelaunchHostBundle",
               "SURequireFeedBundleIdentifier", "SUVerifyUpdateBeforeExtraction"))
    assert not any(release[k] for k in ("SUEnableSystemProfiling", "SUAutomaticallyUpdate",
                   "SUAllowsPackageUpdates", "SUSignedFeedFailureExpirationInterval"))
    assert base.keys().isdisjoint(release)
    info = dict(base, CFBundleIdentifier="test.MacRes.H" + uuid.uuid4().hex[:12],
                CFBundleName="MacRes Update Test", CFBundleDisplayName="MacRes Update Test",
                CFBundleVersion="1", CFBundleShortVersionString="0.0.1")
    app = root / "MacRes.app"
    binary = app / "Contents/MacOS/MacRes"
    plist = app / "Contents/Info.plist"
    binary.parent.mkdir(parents=True)
    (app / "Contents/Resources").mkdir()
    plist.write_bytes(plistlib.dumps(info))
    shutil.copy("dist/MacRes.app/Contents/MacOS/MacRes", binary)
    run("./scripts/embed-updater.sh", app)
    packaged = plistlib.loads(plist.read_bytes())
    assert packaged == {**info, **release}
    key, public = subprocess.check_output(["swift", "-e", """
import CryptoKit
import Foundation
let key = Curve25519.Signing.PrivateKey()
print(key.rawRepresentation.base64EncodedString(), key.publicKey.rawRepresentation.base64EncodedString())
"""]).split()
    directory = root / "web"
    directory.mkdir()
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=directory)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler, bind_and_activate=install) as server:
        url = f"http://127.0.0.1:{server.server_address[1]}/" if install else "https://example.invalid/"
        packaged.update(SUFeedURL=url + "appcast.xml", SUPublicEDKey=public.decode(), SUAutomaticallyUpdate=True)
        plist.write_bytes(plistlib.dumps(packaged))
        run("codesign", "--force", "--sign", "-", "--options", "runtime", app)
        newer = dict(packaged, CFBundleVersion="2", CFBundleShortVersionString="0.0.2")
        appcast.check_order(newer, packaged)
        for name, invalid in [("CFBundleVersion", "1"), ("CFBundleVersion", "2_0"),
                              ("CFBundleShortVersionString", "0.0.1"), ("CFBundleShortVersionString", "0.1.0-beta"),
                              ("CFBundleIdentifier", "test.OtherApp"), ("SUPublicEDKey", release["SUPublicEDKey"])]:
            try:
                appcast.check_order({**newer, name: invalid}, packaged)
            except ValueError:
                continue
            raise AssertionError(f"Invalid {name} accepted")
        replacement = root / "next/MacRes.app"
        run("ditto", app, replacement)
        (replacement / "Contents/Info.plist").write_bytes(plistlib.dumps(newer))
        run("xcrun", "clang", "-fobjc-arc", "-Wall", "-Wextra", "-Werror", "-framework", "AppKit",
            "scripts/check-updates.m", "native/updates.m", "-o", replacement / "Contents/MacOS/MacRes")
        run("codesign", "--force", "--sign", "-", "--options", "runtime", replacement)
        run("codesign", "--verify", "--deep", "--strict", replacement)
        run("ditto", "-c", "-k", "--keepParent", replacement, directory / appcast.ARCHIVE)
        shutil.rmtree(replacement)
        check_feed(directory, newer, key, url + appcast.ARCHIVE)
        print("Verified update packaging, feed fields, version order and rejection of tampered files and wrong key.")
        if install:
            exercise_install(root, app, server, info["CFBundleIdentifier"], owner_first)
            print("Verified installation after the last copy quit." if owner_first else
                  "Verified staging, second-instance deferral, delayed restart, hidden relaunch and Manual selection.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install", action="store_true")
    install = parser.parse_args().install
    for owner_first in ([True, False] if install else [False]):
        with tempfile.TemporaryDirectory(prefix="mr-update-", dir="/private/tmp") as tmp:
            check(Path(tmp), install, owner_first)
