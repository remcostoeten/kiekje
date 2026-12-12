import { describe, expect, it } from "vitest";

import { DOWNLOADS, REPO, type Download, type Release } from "@/kiekje/content";
import { findDownload } from "@/kiekje/release";

const RELEASE: Release = {
  version: "0.1.0-alpha.15",
  url: `${REPO}/releases/tag/v0.1.0-alpha.15`,
  files: [
    { name: "kiekje_0.1.0.alpha.15-1_amd64.deb", size: 1, version: "0.1.0-alpha.15" },
    { name: "kiekje_0.1.0.alpha.15-1_arm64.deb", size: 2, version: "0.1.0-alpha.15" },
    { name: "kiekje.flatpak", size: 3, version: "0.1.0-alpha.14" },
  ],
};

function download(id: string): Download {
  const found = DOWNLOADS.find((item) => item.id === id);
  if (!found) throw new Error(`No download ${id}`);
  return found;
}

describe("findDownload", () => {
  it("picks the file for the processor", () => {
    expect(findDownload(RELEASE, download("deb"), "x86")?.size).toBe(1);
    expect(findDownload(RELEASE, download("deb"), "arm")?.size).toBe(2);
  });

  it("falls back to an older release that has the file", () => {
    expect(findDownload(RELEASE, download("flatpak"), "x86")?.href).toBe(
      `${REPO}/releases/download/v0.1.0-alpha.14/kiekje.flatpak`,
    );
  });

  it("offers nothing when no release has the file", () => {
    expect(findDownload(RELEASE, download("rpm"), "x86")).toBeNull();
    expect(findDownload(RELEASE, download("flatpak"), "arm")).toBeNull();
  });

  it("links to the release page for a file it cannot verify", () => {
    const offline = { version: RELEASE.version, url: RELEASE.url };
    expect(findDownload(offline, download("flatpak"), "x86")?.href).toBe(RELEASE.url);
  });
});
