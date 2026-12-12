import { useEffect, useState } from "react";

import { FALLBACK_RELEASE, REPO, type Download, type Release } from "./content";

type GithubRelease = {
  tag_name?: string;
  html_url?: string;
  assets?: { name: string; size: number }[];
};

export type Arch = "x86" | "arm";

export type DownloadLink = { href: string; version: string; size: number | null };

const ARCH_NAMES: Record<Arch, { deb: string; arch: string }> = {
  x86: { deb: "amd64", arch: "x86_64" },
  arm: { deb: "arm64", arch: "aarch64" },
};

const TAG = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?)$/;
const API = "https://api.github.com/repos/remcostoeten/kiekje/releases?per_page=5";

function versionOf(release: GithubRelease | undefined) {
  return TAG.exec(release?.tag_name ?? "")?.[1] ?? null;
}

/**
 * @name fillTemplate
 * @description Fills a command or file name with a release version and processor type.
 *
 * @example
 * fillTemplate("kiekje_{PACKAGE}-1_{DEB}.deb", "0.1.0-alpha.15", "x86");
 */
export function fillTemplate(template: string, version: string, arch: Arch) {
  return template
    .replaceAll("{PACKAGE}", version.replaceAll("-", "."))
    .replaceAll("{VERSION}", version)
    .replaceAll("{DEB}", ARCH_NAMES[arch].deb)
    .replaceAll("{ARCH}", ARCH_NAMES[arch].arch);
}

/**
 * @name findDownload
 * @description Finds the newest release that really contains a download, since a release
 * can miss a file when one of its builds failed. Without an answer from GitHub it builds
 * the link from the version, or links to the release page for a file without one.
 *
 * @example
 * const link = findDownload(release, DOWNLOADS[0], "x86");
 */
export function findDownload(
  release: Release,
  download: Download,
  arch: Arch,
): DownloadLink | null {
  if (arch === "arm" && !download.arm) return null;
  const { version } = release;
  if (!release.files) {
    const name = fillTemplate(download.file, version, arch);
    const href = name === download.file ? release.url : fileUrl(version, name);
    return { href, version, size: null };
  }
  const file = release.files.find(
    (item) => item.name === fillTemplate(download.file, item.version, arch),
  );
  return file
    ? { href: fileUrl(file.version, file.name), version: file.version, size: file.size }
    : null;
}

function fileUrl(version: string, name: string) {
  return `${REPO}/releases/download/v${version}/${name}`;
}

async function fetchLatestRelease(signal: AbortSignal): Promise<Release | null> {
  const response = await fetch(API, { signal, headers: { accept: "application/vnd.github+json" } });
  if (!response.ok) return null;
  const releases: GithubRelease[] = await response.json();
  const newest = releases[0];
  const version = versionOf(newest);
  if (!version) return null;
  return {
    version,
    url: newest?.html_url?.startsWith(REPO) ? newest.html_url : FALLBACK_RELEASE.url,
    files: releases.flatMap((item) => {
      const tagged = versionOf(item);
      if (!tagged) return [];
      return (item.assets ?? []).map(({ name, size }) => ({ name, size, version: tagged }));
    }),
  };
}

/**
 * @name useLatestRelease
 * @description Returns the newest Kiekje release, pre-releases included. Renders the
 * bundled fallback first and swaps in the GitHub answer once it arrives, so the page
 * never shows a stale version for longer than one request.
 *
 * @example
 * const release = useLatestRelease();
 * return <a href={release.url}>{release.version}</a>;
 */
export function useLatestRelease(): Release {
  const [release, setRelease] = useState(FALLBACK_RELEASE);

  useEffect(() => {
    const controller = new AbortController();
    fetchLatestRelease(controller.signal)
      .then((latest) => {
        if (latest) setRelease(latest);
      })
      .catch(() => {
        // The bundled fallback stays when GitHub is unreachable or rate limited.
      });
    return () => controller.abort();
  }, []);

  return release;
}
