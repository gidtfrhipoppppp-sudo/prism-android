#!/usr/bin/env python3
"""Patch the Tauri-generated Android project for Prism's Android-only pieces.

Tauri regenerates `gen/android` on `tauri android init`; this script is idempotent and adds:
  * storage / network / notification permissions (including All-files access and legacy storage)
  * the androidx FileProvider used to hand private files and folders to other apps safely
  * Share / Open-with intent filters for links and .torrent files (Tao turns them into RunEvent::Opened)
"""

from __future__ import annotations

import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ANDROID = "http://schemas.android.com/apk/res/android"
A = f"{{{ANDROID}}}"


def q(attr: str) -> str:
    return f"{A}{attr}"


def ensure(condition: bool) -> None:
    if not condition:
        raise SystemExit("patch-android-manifest: unexpected generated manifest layout")


def main() -> int:
    root = Path.cwd()
    manifest_path = root / "src-tauri/gen/android/app/src/main/AndroidManifest.xml"
    if not manifest_path.exists():
        # Also accept being run from the repository root.
        alt = Path("app/src-tauri/gen/android/app/src/main/AndroidManifest.xml")
        if alt.exists():
            manifest_path = alt
        else:
            print(f"manifest not found: {manifest_path}", file=sys.stderr)
            return 1
    res_xml = manifest_path.parent / "res/xml"
    res_xml.mkdir(parents=True, exist_ok=True)

    ET.register_namespace("android", ANDROID)
    tree = ET.parse(manifest_path)
    manifest = tree.getroot()
    ensure(manifest.tag == "manifest")

    def add_permission(name: str, max_sdk: str | None = None) -> None:
        for el in manifest.findall("uses-permission"):
            if el.get(q("name")) == name:
                if max_sdk is not None:
                    el.set(q("maxSdkVersion"), max_sdk)
                return
        el = ET.Element("uses-permission", {q("name"): name})
        if max_sdk is not None:
            el.set(q("maxSdkVersion"), max_sdk)
        # Keep permissions before <application> (not strictly required, but tidy).
        children = list(manifest)
        idx = next((i for i, c in enumerate(children) if c.tag == "application"), len(children))
        manifest.insert(idx, el)

    add_permission("android.permission.INTERNET")
    add_permission("android.permission.ACCESS_NETWORK_STATE")
    add_permission("android.permission.POST_NOTIFICATIONS")
    add_permission("android.permission.MANAGE_EXTERNAL_STORAGE")
    add_permission("android.permission.READ_EXTERNAL_STORAGE", "32")
    add_permission("android.permission.WRITE_EXTERNAL_STORAGE", "29")

    application = manifest.find("application")
    ensure(application is not None)
    application.set(q("requestLegacyExternalStorage"), "true")

    # FileProvider: private files, app external Download and shared-storage files are exposed only
    # through content:// URIs that carry a per-intent read grant.
    authority = "${applicationId}.fileprovider"
    provider = None
    for el in application.findall("provider"):
        if el.get(q("authorities")) == authority:
            provider = el
            break
    if provider is None:
        provider = ET.Element(
            "provider",
            {
                q("name"): "androidx.core.content.FileProvider",
                q("authorities"): authority,
                q("exported"): "false",
                q("grantUriPermissions"): "true",
            },
        )
        meta = ET.SubElement(
            provider,
            "meta-data",
            {
                q("name"): "android.support.FILE_PROVIDER_PATHS",
                q("resource"): "@xml/file_paths",
            },
        )
        application.append(provider)

    paths_xml = res_xml / "file_paths.xml"
    paths_xml.write_text(
        """<?xml version="1.0" encoding="utf-8"?>
<paths xmlns:android="http://schemas.android.com/apk/res/android">
    <files-path name="prism_files" path="." />
    <cache-path name="prism_cache" path="." />
    <external-files-path name="prism_external_files" path="." />
    <external-path name="shared_storage" path="." />
    <root-path name="prism_root" path="." />
</paths>
""",
        encoding="utf-8",
    )

    # Activity that receives the launcher intent.
    activity = None
    for act in application.findall("activity"):
        for f in act.findall("intent-filter"):
            if any(a.get(q("name")) == "android.intent.action.MAIN" for a in f.findall("action")):
                activity = act
                break
        if activity is not None:
            break
    ensure(activity is not None)

    def has_filter(action: str, *, mime: str | None = None, scheme: str | None = None) -> bool:
        for f in activity.findall("intent-filter"):
            acts = {a.get(q("name")) for a in f.findall("action")}
            if action not in acts:
                continue
            if mime is not None and not any(d.get(q("mimeType")) == mime for d in f.findall("data")):
                continue
            if scheme is not None and not any(d.get(q("scheme")) == scheme for d in f.findall("data")):
                continue
            return True
        return False

    def add_filter(action: str, *, mimes: tuple[str, ...] = (), schemes: tuple[str, ...] = (), categories: tuple[str, ...] = ("android.intent.category.DEFAULT",)) -> None:
        # Detect by action + the first distinguishing data value so re-runs stay idempotent.
        if has_filter(action, mime=mimes[0] if mimes else None, scheme=schemes[0] if schemes else None):
            return
        f = ET.SubElement(activity, "intent-filter")
        ET.SubElement(f, "action", {q("name"): action})
        for c in categories:
            ET.SubElement(f, "category", {q("name"): c})
        if mimes and schemes:
            for m in mimes:
                for s in schemes:
                    ET.SubElement(f, "data", {q("mimeType"): m, q("scheme"): s})
        else:
            for m in mimes:
                ET.SubElement(f, "data", {q("mimeType"): m})
            for s in schemes:
                ET.SubElement(f, "data", {q("scheme"): s})

    # Share a link/text to Prism (browsers share URLs as text/plain).
    add_filter("android.intent.action.SEND", mimes=("text/plain",))
    # Open / share a .torrent file with Prism.
    add_filter("android.intent.action.SEND", mimes=("application/x-bittorrent",))
    add_filter("android.intent.action.VIEW", mimes=("application/x-bittorrent",))
    add_filter("android.intent.action.VIEW", mimes=("application/x-bittorrent",), schemes=("content", "file"))
    # Magnet links handed to Prism from a browser or another app.
    add_filter(
        "android.intent.action.VIEW",
        schemes=("magnet",),
        categories=("android.intent.category.DEFAULT", "android.intent.category.BROWSABLE"),
    )

    ET.indent(tree, space="    ")
    tree.write(manifest_path, encoding="utf-8", xml_declaration=True)
    print(f"patched {manifest_path}")
    print(f"wrote {paths_xml}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
